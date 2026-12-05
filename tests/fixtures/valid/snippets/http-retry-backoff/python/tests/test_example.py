from code import retry


def test_example():
    calls = []

    def flaky():
        calls.append(1)
        if len(calls) < 2:
            raise TimeoutError
        return "ok"

    assert retry(flaky, attempts=3, base_delay=0) == "ok"
