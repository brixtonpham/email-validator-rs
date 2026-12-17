"""Honest benchmark comparing email-validator-rs against upstream email-validator."""

from __future__ import annotations

import statistics
import time

import email_validator as py_ev
import email_validator_rs as rs_ev


def bench(fn, iters: int = 30, warmup: int = 5) -> float:
    for _ in range(warmup):
        fn()
    times = []
    for _ in range(iters):
        t0 = time.perf_counter()
        fn()
        times.append((time.perf_counter() - t0) * 1000.0)
    return statistics.median(times)


def main() -> None:
    ascii_emails = [f"user.name+{i}@github.com" for i in range(1_000)]
    idna_emails = [f"user{i}@bücher.de" for i in range(1_000)]

    print(
        f"{'Workload':<30} {'email-validator (ms)':>20} {'email-validator-rs (ms)':>24} {'Speedup':>10}"
    )
    print("-" * 88)

    t_py_1 = bench(lambda: py_ev.validate_email("User.Name+tag@GitHub.COM", check_deliverability=False), iters=500)
    t_rs_1 = bench(lambda: rs_ev.validate_email("User.Name+tag@GitHub.COM", check_deliverability=False), iters=500)
    print(f"{'Single ASCII email':<30} {t_py_1:>20.4f} {t_rs_1:>24.4f} {t_py_1 / t_rs_1:>9.1f}x")

    t_py_idna = bench(lambda: py_ev.validate_email("alice@bücher.de", check_deliverability=False), iters=500)
    t_rs_idna = bench(lambda: rs_ev.validate_email("alice@bücher.de", check_deliverability=False), iters=500)
    print(f"{'Single IDNA email':<30} {t_py_idna:>20.4f} {t_rs_idna:>24.4f} {t_py_idna / t_rs_idna:>9.1f}x")

    t_py_1k = bench(lambda: [py_ev.validate_email(e, check_deliverability=False) for e in ascii_emails], iters=10, warmup=2)
    t_rs_1k = bench(lambda: rs_ev.validate_emails(ascii_emails), iters=10, warmup=2)
    print(f"{'Batch 1,000 ASCII (Rayon)':<30} {t_py_1k:>20.3f} {t_rs_1k:>24.3f} {t_py_1k / t_rs_1k:>9.1f}x")

    t_py_1k_idna = bench(lambda: [py_ev.validate_email(e, check_deliverability=False) for e in idna_emails], iters=10, warmup=2)
    t_rs_1k_idna = bench(lambda: rs_ev.validate_emails(idna_emails), iters=10, warmup=2)
    print(f"{'Batch 1,000 IDNA (Rayon)':<30} {t_py_1k_idna:>20.3f} {t_rs_1k_idna:>24.3f} {t_py_1k_idna / t_rs_1k_idna:>9.1f}x")


if __name__ == "__main__":
    main()
