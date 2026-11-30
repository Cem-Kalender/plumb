---
id: decisions-log
type: register
title: Decision log
---
# Decision log

The architecture decisions of the platform. Cite a decision by its key.

## Log
<!-- plumb:anchor adr-log -->

| Key | Decision | Status |
|-----|----------|--------|
| ADR-1 | Use one message queue for all services | accepted |
| ADR-2 | Store events for 90 days | accepted |
| ADR-3 | Deploy twice a week | accepted |
| ADR-4 | Keep one database per service | accepted |
| ADR-5 | Encrypt backups at rest | accepted |
| ADR-6 | Log in a structured format | accepted |
| ADR-7 | Version every public interface | accepted |
| ADR-8 | Review access every quarter | accepted |
| ADR-9 | Run nightly restore tests | accepted |
| ADR-10 | Tag every cloud resource | accepted |
| ADR-11 | Retire unused accounts monthly | accepted |
| ADR-12 | Keep audit logs seven years | accepted |
| ADR-13 | Sign every release | accepted |
| ADR-14 | Rotate keys every year | accepted |
| ADR-15 | Pin build tool versions | accepted |
| ADR-16 | Mirror external packages | accepted |
| ADR-17 | Alert on failed backups | accepted |
| ADR-18 | Cap request sizes | accepted |
| ADR-19 | Use UTC for all timestamps | accepted |
| ADR-20 | Name services by domain | accepted |
| ADR-21 | Keep secrets in the vault | accepted |
| ADR-22 | Scan images before release | accepted |
| ADR-23 | Limit admin roles to two people | accepted |
| ADR-24 | Write runbooks for every service | accepted |
| ADR-25 | Archive closed tickets yearly | accepted |
| ADR-26 | Separate test and production data | accepted |
| ADR-27 | Document every scheduled job | accepted |
| ADR-28 | Use feature flags for risky changes | accepted |
| ADR-29 | Measure error budgets per service | accepted |
| ADR-30 | Hold a review after every outage | accepted |

## Open questions

| Question | Raised by |
|----------|-----------|
| ADR-3 (scope of the deployment window) for hotfixes | platform team |
| ADR-5 (scope of encrypted backups) for exports | security team |
| ADR-8 (scope of the access review) for service accounts | security team |
| ADR-12 (scope of audit logs) for test systems | audit team |
| ADR-21 (scope of the vault) for build secrets | platform team |

## Related reading

- ADR-40 is discussed in the yearly architecture review.
- The review notes are kept by the platform team.
