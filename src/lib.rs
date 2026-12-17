#![forbid(unsafe_code)]

use std::net::{Ipv4Addr, Ipv6Addr};

use rayon::prelude::*;
use unicode_normalization::UnicodeNormalization;

const MAX_EMAIL_LEN: usize = 254;
const MAX_LOCAL_LEN: usize = 64;
const MAX_DOMAIN_LEN: usize = 253;
const MAX_LABEL_LEN: usize = 63;

const SPECIAL_USE_DOMAINS: &[&str] = &[
    "arpa",
    "invalid",
    "local",
    "localhost",
    "onion",
    "test",
    "example",
    "example.com",
    "example.net",
    "example.org",
];

#[derive(Debug, Clone)]
pub struct ValidateOptions {
    pub allow_smtputf8: bool,
    pub allow_empty_local: bool,
    pub allow_quoted_local: bool,
    pub allow_domain_literal: bool,
    pub allow_display_name: bool,
    pub globally_deliverable: bool,
    pub test_environment: bool,
}

impl Default for ValidateOptions {
    fn default() -> Self {
        Self {
            allow_smtputf8: true,
            allow_empty_local: false,
            allow_quoted_local: false,
            allow_domain_literal: false,
            allow_display_name: false,
            globally_deliverable: true,
            test_environment: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedEmail {
    pub original: String,
    pub normalized: String,
    pub local_part: String,
    pub domain: String,
    pub ascii_local_part: Option<String>,
    pub ascii_domain: String,
    pub ascii_email: Option<String>,
    pub smtputf8: bool,
    pub display_name: Option<String>,
}

fn is_atext(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(
            c,
            '!' | '#'
                | '$'
                | '%'
                | '&'
                | '\''
                | '*'
                | '+'
                | '-'
                | '/'
                | '='
                | '?'
                | '^'
                | '_'
                | '`'
                | '{'
                | '|'
                | '}'
                | '~'
        )
}

fn is_unsafe_unicode(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{FEFF}' | '\u{FFFD}'
        )
}

fn split_display_name(
    input: &str,
    allow_display_name: bool,
) -> Result<(Option<String>, &str), String> {
    if !allow_display_name {
        return Ok((None, input));
    }
    let trimmed = input.trim();
    if let Some(open) = trimmed.rfind('<') {
        if let Some(rest) = trimmed.get(open + 1..) {
            if let Some(addr) = rest.strip_suffix('>') {
                let raw_name = trimmed[..open].trim();
                let name = raw_name
                    .strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .unwrap_or(raw_name)
                    .trim();
                let display = (!name.is_empty()).then(|| name.to_string());
                return Ok((display, addr.trim()));
            }
        }
    }
    Ok((None, trimmed))
}

fn validate_local_part(local: &str, opts: &ValidateOptions) -> Result<(String, bool), String> {
    if local.is_empty() {
        if opts.allow_empty_local {
            return Ok((String::new(), false));
        }
        return Err("There must be something before the @-sign.".to_string());
    }

    if local.starts_with('"') && local.ends_with('"') && local.len() >= 2 {
        if !opts.allow_quoted_local {
            return Err("Quoted local parts are not allowed.".to_string());
        }
        let inner = &local[1..local.len() - 1];
        if inner.chars().any(is_unsafe_unicode) {
            return Err("The email address contains an invalid control character.".to_string());
        }
        let is_ascii = local.is_ascii();
        if !is_ascii && !opts.allow_smtputf8 {
            return Err("Internationalized email addresses are not allowed.".to_string());
        }
        if local.len() > MAX_LOCAL_LEN {
            return Err(format!(
                "The email address is too long before the @-sign ({} > {MAX_LOCAL_LEN}).",
                local.len()
            ));
        }
        return Ok((local.to_string(), !is_ascii));
    }

    if local.starts_with('.') {
        return Err("An email address cannot start with a period.".to_string());
    }
    if local.ends_with('.') {
        return Err(
            "An email address cannot have a period immediately before the @-sign.".to_string(),
        );
    }
    if local.contains("..") {
        return Err("An email address cannot have two periods in a row.".to_string());
    }

    let normalized: String = if local.is_ascii() {
        local.to_string()
    } else {
        if !opts.allow_smtputf8 {
            return Err("Internationalized email addresses are not allowed.".to_string());
        }
        local.nfc().collect()
    };

    if normalized.len() > MAX_LOCAL_LEN {
        return Err(format!(
            "The email address is too long before the @-sign ({} > {MAX_LOCAL_LEN}).",
            normalized.len()
        ));
    }

    for ch in normalized.chars() {
        if ch == '.' || is_atext(ch) {
            continue;
        }
        if !ch.is_ascii() && !ch.is_whitespace() && !is_unsafe_unicode(ch) {
            continue;
        }
        return Err(format!(
            "The email address contains invalid character '{}' before the @-sign.",
            ch
        ));
    }

    let smtputf8 = !normalized.is_ascii();
    Ok((normalized, smtputf8))
}

fn validate_domain_part(domain: &str, opts: &ValidateOptions) -> Result<(String, String), String> {
    if domain.is_empty() {
        return Err("There must be something after the @-sign.".to_string());
    }

    if domain.starts_with('[') && domain.ends_with(']') {
        if !opts.allow_domain_literal {
            return Err("A bracketed IP address after the @-sign is not allowed.".to_string());
        }
        let inner = &domain[1..domain.len() - 1];
        if let Some(v6) = inner
            .strip_prefix("IPv6:")
            .or_else(|| inner.strip_prefix("ipv6:"))
        {
            let parsed: Ipv6Addr = v6
                .parse()
                .map_err(|_| "The IPv6 address in brackets is not valid.".to_string())?;
            let canon = format!("[IPv6:{parsed}]");
            return Ok((canon.clone(), canon));
        }
        let parsed: Ipv4Addr = inner
            .parse()
            .map_err(|_| "The IP address in brackets is not valid.".to_string())?;
        let canon = format!("[{parsed}]");
        return Ok((canon.clone(), canon));
    }

    if domain.starts_with('.') {
        return Err(
            "An email address cannot have a period immediately after the @-sign.".to_string(),
        );
    }
    if domain.ends_with('.') {
        return Err("An email address cannot end with a period.".to_string());
    }
    if domain.contains("..") {
        return Err("An email address cannot have two periods in a row.".to_string());
    }
    if domain
        .chars()
        .any(|c| c.is_whitespace() || is_unsafe_unicode(c))
    {
        return Err("The domain name contains invalid characters.".to_string());
    }

    let ascii_domain = idna::domain_to_ascii_strict(domain)
        .map_err(|_| format!("The domain name '{domain}' is not valid."))?;

    if ascii_domain.len() > MAX_DOMAIN_LEN {
        return Err(format!(
            "The email address is too long after the @-sign ({} > {MAX_DOMAIN_LEN}).",
            ascii_domain.len()
        ));
    }

    let labels: Vec<&str> = ascii_domain.split('.').collect();
    for label in &labels {
        if label.is_empty() || label.len() > MAX_LABEL_LEN {
            return Err(format!("The domain label '{label}' has invalid length."));
        }
        if label.starts_with('-') || label.ends_with('-') {
            return Err(format!(
                "The domain label '{label}' cannot start or end with a hyphen."
            ));
        }
        if !label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err(format!(
                "The domain label '{label}' contains invalid characters."
            ));
        }
    }

    if opts.globally_deliverable && !opts.test_environment {
        if labels.len() < 2 {
            return Err(format!(
                "The domain name '{ascii_domain}' is not valid. It should have a period."
            ));
        }
        let tld = labels[labels.len() - 1];
        if tld.bytes().all(|b| b.is_ascii_digit()) {
            return Err(format!(
                "The domain name '{ascii_domain}' has an all-numeric TLD."
            ));
        }
        for reserved in SPECIAL_USE_DOMAINS {
            if ascii_domain == *reserved
                || ascii_domain
                    .strip_suffix(reserved)
                    .is_some_and(|prefix| prefix.ends_with('.'))
            {
                return Err(format!(
                    "The domain name '{ascii_domain}' is a special-use or reserved domain name."
                ));
            }
        }
    }

    let (unicode_domain, res) = idna::domain_to_unicode(&ascii_domain);
    let display_domain = if res.is_ok() {
        unicode_domain
    } else {
        ascii_domain.clone()
    };

    Ok((display_domain, ascii_domain))
}

/// Validates and normalizes an email address according to RFC 5321/5322/6531 + UTS-46 IDNA.
pub fn validate_email(input: &str, opts: &ValidateOptions) -> Result<ValidatedEmail, String> {
    let (display_name, addr) = split_display_name(input, opts.allow_display_name)?;

    let at_pos = addr
        .rfind('@')
        .ok_or_else(|| "An email address must have an @-sign.".to_string())?;
    let local_raw = &addr[..at_pos];
    let domain_raw = &addr[at_pos + 1..];

    if local_raw.contains('@') && !(local_raw.starts_with('"') && local_raw.ends_with('"')) {
        return Err("The email address contains too many @-signs.".to_string());
    }

    let (local_part, smtputf8) = validate_local_part(local_raw, opts)?;
    let (domain, ascii_domain) = validate_domain_part(domain_raw, opts)?;

    let normalized = format!("{local_part}@{domain}");
    if normalized.len() > MAX_EMAIL_LEN {
        return Err(format!(
            "The email address is too long ({} > {MAX_EMAIL_LEN}).",
            normalized.len()
        ));
    }

    let (ascii_local_part, ascii_email) = if smtputf8 {
        (None, None)
    } else {
        (
            Some(local_part.clone()),
            Some(format!("{local_part}@{ascii_domain}")),
        )
    };

    Ok(ValidatedEmail {
        original: input.to_string(),
        normalized,
        local_part,
        domain,
        ascii_local_part,
        ascii_domain,
        ascii_email,
        smtputf8,
        display_name,
    })
}

/// Validates a batch of emails in parallel using Rayon.
#[must_use]
pub fn validate_emails_batch(emails: &[String], opts: &ValidateOptions) -> Vec<(bool, String)> {
    let run = |email: &String| match validate_email(email, opts) {
        Ok(v) => (true, v.normalized),
        Err(e) => (false, e),
    };
    if emails.len() < 16 {
        return emails.iter().map(run).collect();
    }
    emails.par_iter().map(run).collect()
}

#[cfg(feature = "python")]
mod py_bindings {
    use super::*;
    use pyo3::exceptions::PyValueError;
    use pyo3::prelude::*;

    #[pyfunction]
    #[pyo3(signature = (
        email,
        allow_smtputf8=true,
        allow_empty_local=false,
        allow_quoted_local=false,
        allow_domain_literal=false,
        allow_display_name=false,
        globally_deliverable=true,
        test_environment=false
    ))]
    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::type_complexity)]
    fn validate_email_py(
        email: &str,
        allow_smtputf8: bool,
        allow_empty_local: bool,
        allow_quoted_local: bool,
        allow_domain_literal: bool,
        allow_display_name: bool,
        globally_deliverable: bool,
        test_environment: bool,
    ) -> PyResult<(
        String,
        String,
        String,
        String,
        Option<String>,
        String,
        Option<String>,
        bool,
        Option<String>,
    )> {
        let opts = ValidateOptions {
            allow_smtputf8,
            allow_empty_local,
            allow_quoted_local,
            allow_domain_literal,
            allow_display_name,
            globally_deliverable,
            test_environment,
        };
        let v = validate_email(email, &opts).map_err(PyValueError::new_err)?;
        Ok((
            v.original,
            v.normalized,
            v.local_part,
            v.domain,
            v.ascii_local_part,
            v.ascii_domain,
            v.ascii_email,
            v.smtputf8,
            v.display_name,
        ))
    }

    #[pyfunction]
    #[pyo3(signature = (
        emails,
        allow_smtputf8=true,
        allow_empty_local=false,
        allow_quoted_local=false,
        allow_domain_literal=false,
        allow_display_name=false,
        globally_deliverable=true,
        test_environment=false
    ))]
    #[allow(clippy::too_many_arguments)]
    fn validate_emails_py(
        py: Python<'_>,
        emails: Vec<String>,
        allow_smtputf8: bool,
        allow_empty_local: bool,
        allow_quoted_local: bool,
        allow_domain_literal: bool,
        allow_display_name: bool,
        globally_deliverable: bool,
        test_environment: bool,
    ) -> Vec<(bool, String)> {
        let opts = ValidateOptions {
            allow_smtputf8,
            allow_empty_local,
            allow_quoted_local,
            allow_domain_literal,
            allow_display_name,
            globally_deliverable,
            test_environment,
        };
        py.detach(move || validate_emails_batch(&emails, &opts))
    }

    #[pymodule]
    fn _core(m: &Bound<'_, PyModule>) -> PyResult<()> {
        m.add_function(wrap_pyfunction!(validate_email_py, m)?)?;
        m.add_function(wrap_pyfunction!(validate_emails_py, m)?)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_ascii_and_idna_emails() {
        let opts = ValidateOptions::default();
        let v = validate_email("User.Name+tag@GitHub.COM", &opts).unwrap();
        assert_eq!(v.normalized, "User.Name+tag@github.com");
        assert_eq!(v.ascii_domain, "github.com");
        assert!(!v.smtputf8);

        let idna_v = validate_email("user@bücher.de", &opts).unwrap();
        assert_eq!(idna_v.ascii_domain, "xn--bcher-kva.de");
        assert_eq!(idna_v.domain, "bücher.de");
    }

    #[test]
    fn rejects_invalid_and_reserved_emails() {
        let opts = ValidateOptions::default();
        for bad in [
            "no-at-sign",
            "@github.com",
            "user@",
            ".leading@github.com",
            "trailing.@github.com",
            "two..dots@github.com",
            "user@localhost",
            "user@example.com",
            "user@123.456",
            "user@-bad.com",
        ] {
            assert!(validate_email(bad, &opts).is_err(), "{bad} should fail");
        }

        let test_opts = ValidateOptions {
            test_environment: true,
            ..ValidateOptions::default()
        };
        assert!(validate_email("user@example.com", &test_opts).is_ok());
    }

    #[test]
    fn supports_display_name_and_domain_literals() {
        let opts = ValidateOptions {
            allow_display_name: true,
            allow_domain_literal: true,
            ..ValidateOptions::default()
        };
        let v = validate_email("Brixton Pham <dev@github.com>", &opts).unwrap();
        assert_eq!(v.display_name.as_deref(), Some("Brixton Pham"));
        assert_eq!(v.normalized, "dev@github.com");

        let ip = validate_email("admin@[192.0.2.1]", &opts).unwrap();
        assert_eq!(ip.domain, "[192.0.2.1]");
    }
}
