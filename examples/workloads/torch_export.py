"""PyTorch's own ``torch.export`` with dynamic shapes, on SymPy or on bela.

The other workloads imitate how projects use SymPy; this one runs the real
thing. ``torch.export`` traces a model with dynamic dimensions, and PyTorch's
``ShapeEnv`` does all of its symbolic shape reasoning with SymPy. With
``--backend sympy_bela`` every ``sympy`` import inside PyTorch is redirected to
bela (``bench/_sympy_redirect.py``, the shim that runs SymPy's own test
suite on bela), so the export runs PyTorch's unmodified code on bela.

``--size`` picks the model:

- ``resnet``: a ResNet-50 with dynamic batch size, height and width;
- ``transformer``: six transformer encoder layers with dynamic batch size and
  sequence length;
- ``datadep`` (or ``datadep:N`` for N stages, default 6): data-dependent sizes (boolean masking, ``nonzero``), which
  give PyTorch "unbacked" symbols with no example value; models like this
  are where the PyTorch devlog's 264 s export came from.

PyTorch is not a project dependency:

    uv run --with torch python examples/workloads/torch_export.py --backend sympy_bela --size resnet

The fingerprint covers the exported program's range constraints and graph
code, so SymPy and bela runs must print identically.
"""

import sys
from pathlib import Path

from _common import Timer, parse, report


def redirect_sympy_to_bela():
    import sympy  # noqa: F401  (the redirect learns SymPy's names from it)

    sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "bench"))
    from _sympy_redirect import install_redirect

    install_redirect([False])


def resnet50(torch):
    nn = torch.nn

    class Bottleneck(nn.Module):
        def __init__(self, cin, width, stride):
            super().__init__()
            cout = width * 4
            self.conv1 = nn.Conv2d(cin, width, 1, bias=False)
            self.bn1 = nn.BatchNorm2d(width)
            self.conv2 = nn.Conv2d(width, width, 3, stride, 1, bias=False)
            self.bn2 = nn.BatchNorm2d(width)
            self.conv3 = nn.Conv2d(width, cout, 1, bias=False)
            self.bn3 = nn.BatchNorm2d(cout)
            self.down = None
            if stride != 1 or cin != cout:
                self.down = nn.Sequential(
                    nn.Conv2d(cin, cout, 1, stride, bias=False), nn.BatchNorm2d(cout)
                )

        def forward(self, x):
            y = torch.relu(self.bn1(self.conv1(x)))
            y = torch.relu(self.bn2(self.conv2(y)))
            y = self.bn3(self.conv3(y))
            return torch.relu(y + (x if self.down is None else self.down(x)))

    class ResNet(nn.Module):
        def __init__(self):
            super().__init__()
            self.stem = nn.Sequential(
                nn.Conv2d(3, 64, 7, 2, 3, bias=False),
                nn.BatchNorm2d(64),
                nn.ReLU(),
                nn.MaxPool2d(3, 2, 1),
            )
            layers, cin = [], 64
            for stage, count in enumerate([3, 4, 6, 3]):
                width = 64 * 2**stage
                for block in range(count):
                    stride = 2 if stage > 0 and block == 0 else 1
                    layers.append(Bottleneck(cin, width, stride))
                    cin = width * 4
            self.layers = nn.Sequential(*layers)
            self.fc = nn.Linear(cin, 1000)

        def forward(self, x):
            x = self.layers(self.stem(x))
            x = torch.flatten(torch.nn.functional.adaptive_avg_pool2d(x, 1), 1)
            return self.fc(x)

    model = ResNet().eval()
    batch = torch.export.Dim("batch", min=1, max=1024)
    height = torch.export.Dim("height", min=64, max=4096)
    width = torch.export.Dim("width", min=64, max=4096)
    example = (torch.randn(2, 3, 224, 224),)
    return model, example, {"x": {0: batch, 2: height, 3: width}}


def transformer(torch):
    nn = torch.nn

    class Encoder(nn.Module):
        def __init__(self):
            super().__init__()
            layer = nn.TransformerEncoderLayer(256, 8, 1024, dropout=0.0, batch_first=True)
            self.encoder = nn.TransformerEncoder(layer, 6, enable_nested_tensor=False)
            self.head = nn.Linear(256, 32)

        def forward(self, x):
            h = self.encoder(x)
            b, s, d = h.shape
            # Reshapes like attention head splitting do.
            h = h.reshape(b, s, 8, d // 8).transpose(1, 2).reshape(b * 8, s, d // 8)
            return self.head(h.reshape(b, 8, s, d // 8).transpose(1, 2).reshape(b, s, d))

    model = Encoder().train()  # train mode: no fused fast path
    batch = torch.export.Dim("batch", min=1, max=512)
    seq = torch.export.Dim("seq", min=2, max=8192)
    example = (torch.randn(4, 64, 256),)
    return model, example, {"x": {0: batch, 1: seq}}


def datadep(torch, stages=6):
    nn = torch.nn

    class Masked(nn.Module):
        def __init__(self):
            super().__init__()
            self.lins = nn.ModuleList(nn.Linear(16, 16) for _ in range(stages))

        def forward(self, x):
            outs = []
            for lin in self.lins:
                keep = x[x.sum(1) > 0]  # data-dependent number of rows
                idx = torch.nonzero(keep[:, 0] > 0)  # another one
                picked = keep[idx[:, 0]]
                torch._check(picked.shape[0] <= keep.shape[0])
                h = lin(picked).reshape(-1, 4, 4)
                outs.append(h.sum(0))
                x = torch.cat([x, h.reshape(-1, 16)], 0)
            return torch.stack(outs).sum(0), x.shape[0]

    model = Masked().eval()
    rows = torch.export.Dim("rows", min=2, max=100000)
    example = (torch.randn(64, 16),)
    return model, example, {"x": {0: rows}}


MODELS = {"resnet": resnet50, "transformer": transformer, "datadep": datadep}


def main():
    args = parse(
        __doc__.splitlines()[0], "model: resnet, transformer or datadep", "resnet"
    )
    t = Timer()
    with t("import torch"):
        if args.backend == "sympy_bela":
            redirect_sympy_to_bela()
        import torch
    name, _, count = args.size.partition(":")
    model, example, dynamic = (
        MODELS[name](torch, int(count)) if count else MODELS[name](torch)
    )
    with t("export"):
        program = torch.export.export(model, example, dynamic_shapes=dynamic)
    constraints = sorted((str(k), str(v)) for k, v in program.range_constraints.items())
    report(
        args,
        t,
        [constraints, program.graph_module.code],
        torch=torch.__version__,
        symbols=len(constraints),
    )


if __name__ == "__main__":
    main()
