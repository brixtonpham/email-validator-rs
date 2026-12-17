import pytest

from email_validator_rs import (
    EmailNotValidError,
    EmailSyntaxError,
    validate_email,
    validate_emails,
)


def test_basic_and_idna_normalization():
    res = validate_email("User.Name+tag@GitHub.COM", check_deliverability=False)
    assert res.normalized == "User.Name+tag@github.com"
    assert res.email == res.normalized
    assert res.local_part == "User.Name+tag"
    assert res.ascii_domain == "github.com"
    assert res.smtputf8 is False

    idna_res = validate_email("alice@bücher.de", check_deliverability=False)
    assert idna_res.ascii_domain == "xn--bcher-kva.de"
    assert idna_res.domain == "bücher.de"


def test_syntax_and_special_use_rejections():
    for bad in [
        "missing-at",
        "@github.com",
        "user@",
        ".lead@github.com",
        "trail.@github.com",
        "a..b@github.com",
        "user@localhost",
        "user@example.com",
        "user@123.456",
        "user@-bad.com",
        "user@bad\u200b.com",
    ]:
        with pytest.raises(EmailSyntaxError):
            validate_email(bad, check_deliverability=False)

    assert issubclass(EmailSyntaxError, EmailNotValidError)
    assert issubclass(EmailNotValidError, ValueError)
    ok = validate_email("user@example.com", check_deliverability=False, test_environment=True)
    assert ok.normalized == "user@example.com"


def test_display_name_and_domain_literals():
    res = validate_email(
        'Brixton Pham <dev@github.com>',
        allow_display_name=True,
        check_deliverability=False,
    )
    assert res.display_name == "Brixton Pham"
    assert res.normalized == "dev@github.com"

    ip_res = validate_email(
        "admin@[192.0.2.1]",
        allow_domain_literal=True,
        check_deliverability=False,
    )
    assert ip_res.domain == "[192.0.2.1]"


def test_rayon_batch_matches_single():
    emails = [
        f"user{i}@github.com" if i % 2 == 0 else f"bad..{i}@github.com"
        for i in range(100)
    ]
    results = validate_emails(emails)
    assert len(results) == 100
    for i, (ok, val) in enumerate(results):
        if i % 2 == 0:
            assert ok is True
            assert val == f"user{i}@github.com"
        else:
            assert ok is False


def test_parity_with_upstream_email_validator():
    upstream = pytest.importorskip("email_validator")
    valid_cases = [
        "alice@github.com",
        "Bob.Smith+ci@PYTHON.ORG",
        "user@bücher.de",
    ]
    for addr in valid_cases:
        rs = validate_email(addr, check_deliverability=False)
        py = upstream.validate_email(addr, check_deliverability=False)
        assert rs.normalized == py.normalized
        assert rs.ascii_domain == py.ascii_domain

    invalid_cases = ["no-at", "a..b@github.com", "user@localhost", "user@-bad.com"]
    for addr in invalid_cases:
        with pytest.raises(EmailNotValidError):
            validate_email(addr, check_deliverability=False)
        with pytest.raises(upstream.EmailNotValidError):
            upstream.validate_email(addr, check_deliverability=False)
