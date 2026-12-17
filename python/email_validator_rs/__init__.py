"""Fast, RFC 5321/5322/6531 + IDNA UTS-46 Rust drop-in replacement for email-validator."""

from __future__ import annotations

from collections.abc import Sequence
from dataclasses import dataclass

from ._core import validate_email_py, validate_emails_py

__version__ = "0.1.0"
__all__ = [
    "EmailNotValidError",
    "EmailSyntaxError",
    "ValidatedEmail",
    "validate_email",
    "validate_emails",
    "__version__",
]


class EmailNotValidError(ValueError):
    """Base exception raised when an email address is not valid."""


class EmailSyntaxError(EmailNotValidError):
    """Raised when an email address fails syntax or domain validation."""


@dataclass(frozen=True)
class ValidatedEmail:
    """Validated and normalized email metadata matching ``email_validator.ValidatedEmail``."""

    original: str
    normalized: str
    local_part: str
    domain: str
    ascii_local_part: str | None
    ascii_domain: str
    ascii_email: str | None
    smtputf8: bool
    display_name: str | None = None

    @property
    def email(self) -> str:
        """Backward-compatible alias for ``normalized``."""
        return self.normalized


def validate_email(
    email: str | bytes,
    *,
    allow_smtputf8: bool = True,
    allow_empty_local: bool = False,
    allow_quoted_local: bool = False,
    allow_domain_literal: bool = False,
    allow_display_name: bool = False,
    check_deliverability: bool = False,
    test_environment: bool = False,
    globally_deliverable: bool = True,
) -> ValidatedEmail:
    """Validate and normalize an email address.

    Note: ``check_deliverability`` defaults to ``False`` (matching Pydantic v2's hot path);
    offline syntax + RFC 5321/5322/6531 + IDNA UTS-46 validation runs in Rust.
    """
    _ = check_deliverability
    if isinstance(email, bytes):
        try:
            email_str = email.decode("ascii")
        except UnicodeDecodeError as exc:
            raise EmailSyntaxError("Email bytes must be valid ASCII.") from exc
    elif isinstance(email, str):
        email_str = email
    else:
        raise EmailSyntaxError(f"Email must be str or bytes, got {type(email).__name__}.")

    try:
        (
            original,
            normalized,
            local_part,
            domain,
            ascii_local_part,
            ascii_domain,
            ascii_email,
            smtputf8,
            display_name,
        ) = validate_email_py(
            email_str,
            allow_smtputf8,
            allow_empty_local,
            allow_quoted_local,
            allow_domain_literal,
            allow_display_name,
            globally_deliverable,
            test_environment,
        )
    except ValueError as exc:
        raise EmailSyntaxError(str(exc)) from None

    return ValidatedEmail(
        original=original,
        normalized=normalized,
        local_part=local_part,
        domain=domain,
        ascii_local_part=ascii_local_part,
        ascii_domain=ascii_domain,
        ascii_email=ascii_email,
        smtputf8=smtputf8,
        display_name=display_name,
    )


def validate_emails(
    emails: Sequence[str],
    *,
    allow_smtputf8: bool = True,
    allow_empty_local: bool = False,
    allow_quoted_local: bool = False,
    allow_domain_literal: bool = False,
    allow_display_name: bool = False,
    test_environment: bool = False,
    globally_deliverable: bool = True,
) -> list[tuple[bool, str]]:
    """Validate a batch of emails in parallel across CPU cores (GIL released via Rayon).

    Returns ``(True, normalized_email)`` for valid addresses and ``(False, error_message)``
    for invalid addresses.
    """
    return validate_emails_py(
        list(emails),
        allow_smtputf8,
        allow_empty_local,
        allow_quoted_local,
        allow_domain_literal,
        allow_display_name,
        globally_deliverable,
        test_environment,
    )
