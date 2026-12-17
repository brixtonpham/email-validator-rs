# email-validator-rs

Fast, RFC 5321/5322/6531 + IDNA UTS-46 Rust drop-in replacement for Python's [`email-validator`](https://github.com/JoshData/python-email-validator) (the Pydantic v2 / FastAPI `EmailStr` validator) with GIL-released Rayon parallel batch validation.

## Install

```bash
pip install email-validator-rs
```

## Quick start

```python
from email_validator_rs import validate_email, validate_emails, EmailNotValidError

info = validate_email("User.Name+tag@GitHub.COM", check_deliverability=False)
print(info.normalized)    # "User.Name+tag@github.com"
print(info.ascii_domain)  # "github.com"

# Parallel batch validation across CPU cores (GIL released via Rayon)
results = validate_emails(["alice@github.com", "bad..email@github.com"])
# [(True, "alice@github.com"), (False, "An email address cannot have two periods in a row.")]
```

## Features

- `#![forbid(unsafe_code)]` in the Rust core.
- Full RFC 5321/5322/6531 syntax + strict UTS-46 IDNA (`idna` crate) + NFC normalization.
- Rejects special-use/reserved domains (`.localhost`, `.invalid`, `example.com`, all-numeric TLDs) unless `test_environment=True` or `globally_deliverable=False`.
- Rejects zero-width / BiDi / control characters (`\u200b`..`\u200f`, `\u202a`..`\u202e`, `\ufeff`, `\ufffd`).
- Supports `allow_display_name`, `allow_domain_literal` (IPv4 & IPv6), `allow_quoted_local`, `allow_smtputf8`, and `allow_empty_local`.

## Benchmarks

Measured on Apple Silicon (`Python 3.12`, `email-validator 2.4.0`, `python scripts/bench_email_validator.py`):

| Workload | `email-validator` | `email-validator-rs` | Speedup |
| --- | ---: | ---: | ---: |
| Single ASCII email | 0.0122 ms | 0.0015 ms | **8.1×** |
| Single IDNA email | 0.0370 ms | 0.0018 ms | **20.6×** |
| Batch 1,000 ASCII (Rayon) | 11.875 ms | 0.341 ms | **34.9×** |
| Batch 1,000 IDNA (Rayon) | 36.930 ms | 0.384 ms | **96.1×** |

## License

MIT
