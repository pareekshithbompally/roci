# Quillon Payments Gateway Incident Runbook

## Purpose and Scope

This runbook tells the on-call engineer how to detect, triage, mitigate and close incidents on the Quillon Payments Gateway, which authorises card and bank-transfer payments for merchants and settles them in nightly batches. It covers the authorisation API, the settlement service, the merchant webhook dispatcher and the reconciliation jobs. It does not cover the merchant dashboard, which has its own runbook.

Runbook owner: payments reliability team. Last reviewed: 2 November 2026 by Saoirse Pellam.

## Severity Levels

| Severity | Definition | Response time | Update cadence |
|---|---|---|---|
| SEV-1 | Authorisations failing for more than 5% of traffic, or settlement missed | 5 minutes | every 15 minutes |
| SEV-2 | Degraded latency above 2 seconds p95, or one acquirer link down | 15 minutes | every 30 minutes |
| SEV-3 | Webhook delays over 10 minutes, or a single merchant affected | 1 hour | every 2 hours |
| SEV-4 | Cosmetic or internal-only issue | next working day | at resolution |

When in doubt, declare the higher severity. Downgrading later is cheap; a late SEV-1 is not.

## Roles

- **Incident commander (IC)**: owns decisions and communication. The primary on-call engineer is IC until they hand over.
- **Operations lead**: runs commands and changes, and narrates them in the incident channel.
- **Communications lead**: writes merchant status updates. Required for SEV-1 and SEV-2.
- **Scribe**: keeps the timeline. For SEV-1, the secondary on-call engineer acts as scribe.

## Detection

### Alerts

Alerts arrive from the monitoring system in the payments-alerts channel and page the primary on-call engineer. The main alerts are:

- Authorisation success rate below 97% for 3 minutes.
- Authorisation p95 latency above 2 seconds for 5 minutes.
- Settlement batch not started by 01:15 UTC.
- Webhook queue depth above 50,000 messages.
- Reconciliation mismatch above 0.01% of settled value.

### Customer reports

Merchant support may open an incident directly when three or more merchants report the same symptom within 30 minutes. Support tickets for incidents are tagged `gateway-incident`.

## Triage

### First five minutes

1. Acknowledge the page within 5 minutes.
2. Open an incident channel named `inc-<date>-<short-name>`.
3. Check the gateway health dashboard for authorisation rate, latency and acquirer status.
4. Declare a severity using the table above.
5. Post the first status message, even if it only says what is known so far.

### Narrowing down

Check in this order: recent deployments in the last 2 hours, acquirer link status, database replication lag, and certificate expiry warnings. Most incidents in the last year traced back to a deployment or to an acquirer outage.

## Error Code Reference

| Code | Meaning | First action |
|---|---|---|
| E-1009 | Acquirer rejected request format | Check for a deployment that changed the message mapper |
| E-2204 | Token vault unreachable | Fail over to the secondary vault cluster |
| E-2271 | Duplicate idempotency key with different payload | Contact the merchant; do not retry |
| E-3107 | Settlement batch timeout | Split the batch by acquirer and rerun |
| E-3150 | Settlement file rejected by bank | Check file checksum and cut-off time |
| E-4402 | Webhook signing key expired | Rotate the signing key from the key console |
| E-5120 | Reconciliation ledger lock held too long | Kill the stuck reconciliation job |

## Mitigation Playbooks

### Acquirer outage

If one acquirer is failing, route its traffic to the backup acquirer using the routing console. Routing changes take effect within 60 seconds. Do not route more than 40% of total traffic to the backup acquirer, because its contract caps daily volume at 2.5 million transactions.

### Settlement batch timeout (E-3107)

The settlement batch must finish before the bank cut-off at 04:30 UTC. When E-3107 appears:

1. Stop the running batch from the settlement console.
2. Split it by acquirer using `settle split --by acquirer`.
3. Rerun each part, largest first.
4. If any part is still running at 04:00 UTC, call the bank operations desk and request a cut-off extension. Extensions of up to 45 minutes are usually granted.

A missed settlement is always SEV-1, because merchants are paid a day late.

### Token vault failure (E-2204)

The primary vault cluster runs in North Delta and the secondary in Southreach. Failover is triggered with `vault failover --to secondary` and takes about 4 minutes. During failover, new card tokenisations fail but authorisations using existing tokens keep working from cache.

### Webhook backlog

When the webhook queue passes 50,000 messages, scale the dispatcher from 8 to 24 workers. Merchants with endpoints returning errors for more than 15 minutes are moved to the slow lane automatically so they do not block others. Webhooks are retried for 72 hours with exponential backoff before they are dropped and logged.

### Bad deployment

Roll back first and investigate later. Every gateway service can be rolled back to the previous version with one command, and a rollback takes about 6 minutes. The IC does not need approval from the change board to roll back.

## Communication

### Internal

Post updates in the incident channel at the cadence in the severity table. For SEV-1, page the head of payments and the duty executive within 15 minutes of declaring.

### Merchants

The communications lead posts to the merchant status page within 20 minutes of a SEV-1 or SEV-2 being declared. Status updates use the approved templates and never name an acquirer or bank.

## Escalation

| Situation | Escalate to | How |
|---|---|---|
| No acknowledgement after 5 minutes | Secondary on-call | Automatic re-page |
| No acknowledgement after 10 minutes | Engineering manager on duty | Automatic re-page |
| Suspected data breach | Security incident team | Phone the security hotline, ext. 7700 |
| Bank cut-off at risk | Bank operations desk | Phone, number in the contacts sheet |
| Merchant losses above 50,000 | Head of payments | Phone, then incident channel |

The on-call rota for the month is published in the on-call rotation sheet.

## Closing an Incident

An incident can be closed when the triggering alerts have been clear for 30 minutes and the IC confirms that no merchant is still affected. Before closing:

1. Post a final status update to merchants.
2. Record start time, detection time, mitigation time and end time.
3. Create follow-up tickets for every action item.

## Post-Incident Review

Every SEV-1 and SEV-2 needs a written review within 5 working days. Reviews are blameless and follow the standard template: summary, impact, timeline, contributing factors, what went well, and actions. Actions from SEV-1 reviews must have an owner and a due date no more than 30 days away.

## Dependencies

| Dependency | Owner | Failure impact |
|---|---|---|
| Primary acquirer link | Payments partnerships | Authorisations for that acquirer fail |
| Token vault | Security engineering | New card tokenisation fails |
| Ledger database | Payments data team | Settlement and reconciliation stop |
| Message queue | Platform team | Webhooks delayed |
| Fraud scoring service | Risk engineering | Authorisations fall back to rules only |

When the fraud scoring service is unavailable, the gateway applies the fallback rule set automatically. The fallback declines transactions above 2,000 from cards never seen before and flags the rest for review. Do not disable the fallback rule set without approval from risk engineering.

## Maintenance and Change Freeze

Planned maintenance on the gateway runs on Wednesdays between 02:00 and 03:00 UTC, outside the settlement window. No changes are allowed during the settlement window from 01:00 to 04:30 UTC. A full change freeze applies from 25 November to 2 December each year to cover the peak shopping period, and again from 20 December to 2 January.

## Past Incidents

| Date | Severity | Summary | Duration |
|---|---|---|---|
| 14 Feb 2026 | SEV-1 | Settlement batch timeout after ledger index rebuild | 3 h 05 min |
| 9 May 2026 | SEV-2 | Backup acquirer link certificate expired | 47 min |
| 21 Jul 2026 | SEV-1 | Token vault primary cluster lost quorum | 1 h 12 min |
| 3 Sep 2026 | SEV-3 | Webhook backlog after a large merchant's endpoint failed | 2 h 30 min |
| 28 Oct 2026 | SEV-2 | Deployment changed message mapper, causing E-1009 errors | 38 min |

The February incident led to the rule that the settlement batch is split by acquirer as soon as E-3107 appears, instead of waiting for a second timeout.

## Useful Commands

| Task | Command |
|---|---|
| Show acquirer status | `gw acquirers status` |
| Roll back a service | `gw rollback <service>` |
| Split settlement batch | `settle split --by acquirer` |
| Fail over token vault | `vault failover --to secondary` |
| Drain webhook slow lane | `hooks drain --lane slow` |
