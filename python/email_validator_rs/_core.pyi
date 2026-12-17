def validate_email_py(
    email: str,
    allow_smtputf8: bool = True,
    allow_empty_local: bool = False,
    allow_quoted_local: bool = False,
    allow_domain_literal: bool = False,
    allow_display_name: bool = False,
    globally_deliverable: bool = True,
    test_environment: bool = False,
) -> tuple[str, str, str, str, str | None, str, str | None, bool, str | None]: ...

def validate_emails_py(
    emails: list[str],
    allow_smtputf8: bool = True,
    allow_empty_local: bool = False,
    allow_quoted_local: bool = False,
    allow_domain_literal: bool = False,
    allow_display_name: bool = False,
    globally_deliverable: bool = True,
    test_environment: bool = False,
) -> list[tuple[bool, str]]: ...
