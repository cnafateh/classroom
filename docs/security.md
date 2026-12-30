# Security controls and verification

[فارسی](security.fa.md) · [Reporting policy](../SECURITY.md)

The application assigns roles based on teacher authentication, class ownership and server-side session state. A guest name is a display label. Verification applies to the current prototype and the controls listed below.

| Control | Implementation and verification |
|---|---|
| Authorization | Owner and session checks on lifecycle and moderation actions. Tests exercise a guest, a different teacher, and a command from an expired class generation. |
| Cookies and sessions | Random session tokens with HttpOnly and SameSite=Strict, Secure in HTTPS mode, rotation at login and revocation at logout. The HTTPS test checks Secure and HSTS headers. Proxy TLS needs deployment verification. |
| Browser request checks | The configured Host is required, and write requests require the configured Origin. Tests cover invalid hosts, invalid and missing origins, and request-size limits. |
| Password storage and login | Argon2id with 19 MiB, two iterations and independently generated salts. The server bounds attempts and concurrent verification. Per-source rate controls at the proxy and denial-of-service testing remain deployment work. |
| Injection and browser policy | Parameterized SQLite queries, bounded input, text nodes for names and chat, and a restrictive content security policy. The browser suite checks literal display of HTML-like chat. |
| Data retention | SQLite holds teacher accounts and class titles and links. Active logins and lesson state are held in memory. Backup guidance is available, and operators need to test restore on their own host. |
| Media permissions | The server issues a 45-second join ticket for one room and one identity. Guests receive listen-only tickets and can enable only their microphone through a server-side permission update after manual grant. LiveKit revokes publishing when the teacher ends the turn. Room creation is explicit, and ending a lesson deletes its SFU room. |
| Supply chain | Lockfiles, pinned Actions and base images, restricted CI permissions, and dependency-update configuration. Run independent security and deployment reviews before an internet-facing release. |

[OWASP ASVS](https://asvs.owasp.org/) · [OWASP Top 10:2025](https://top10.owasp.org/2025/) · [OWASP password storage](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html)
