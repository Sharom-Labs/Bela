import pytest


@pytest.fixture(scope="module", autouse=True)
def _close_example_runners():
    """The processes the examples are forked from hold marimo, IPython, and
    matplotlib: end them with the file that used them."""
    yield
    import example_compare

    example_compare.close_runners()
