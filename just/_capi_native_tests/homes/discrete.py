HOMES = {}
MODULE_OPS = {}

HOMES.update(
    dict.fromkeys(
        (
            "convolution_fft",
            "convolution_ntt",
            "convolution_fwht",
            "convolution_subset",
            "convolution_int",
        ),
        "discrete.convolutions",
    )
)

HOMES["linrec"] = "discrete.recurrences"

HOMES["linrec_coeffs"] = "discrete.recurrences"
