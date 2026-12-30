"""Send each xdist test report as one block of bytes.

execnet writes and reads a report value by value in Python, which was most of
the controller's work: 300,000 reports in a full run. A marshalled block is one
value to it. Worker and controller are the same Python, as marshal requires.
"""

import marshal

import pytest

KEY = "$bela_marshalled"


@pytest.hookimpl(wrapper=True, tryfirst=True)
def pytest_report_to_serializable(config, report):
    data = yield
    if data is None or not hasattr(config, "workerinput"):
        return data
    try:
        return {KEY: marshal.dumps(data)}
    except ValueError:  # A value marshal doesn't know: execnet's to judge.
        return data


@pytest.hookimpl(tryfirst=True)
def pytest_report_from_serializable(config, data):
    if KEY not in data:
        return None
    # xdist adds keys of its own around the block.
    data = dict(data)
    inner = marshal.loads(data.pop(KEY))
    return config.hook.pytest_report_from_serializable(
        config=config, data={**inner, **data}
    )
