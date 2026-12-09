# Orvanta 3.0 Release Notes

## Summary

Orvanta 3.0 is a major release of Orvanta, the workflow automation server built by Pellucid Works. Orvanta 3.0 was released on 22 September 2026 and is supported until 30 September 2028. It introduces a new scheduler, a rewritten plugin interface, and the first stable version of the audit trail.

## Highlights

- A new scheduler that plans runs from a dependency graph instead of fixed time slots.
- Plugin interface version 2, with typed inputs and outputs.
- Audit trail promoted from preview to stable.
- Native support for secret references, so credentials no longer appear in workflow files.
- Faster start-up on large installations.

## Upgrade Requirements

### Supported upgrade paths

This release can be installed directly over 2.8.x and 2.9.x. Installations on 2.7 or earlier must first upgrade to 2.9.4 and run the 2.9 database migration before moving to 3.0.

### System requirements

| Component | Minimum | Recommended |
|---|---|---|
| CPU cores | 4 | 8 |
| Memory | 8 GB | 16 GB |
| Database | PostgreSQL-compatible 13 | PostgreSQL-compatible 15 |
| Free disk for migration | 20 GB | 50 GB |
| Java-compatible runtime | 17 | 21 |

### Migration time

The database migration rewrites the run history table. On a reference installation with 40 million historical runs, the migration took 3 hours 10 minutes. Administrators can archive run history older than 12 months beforehand to shorten it.

## New Scheduler

### How it works

The scheduler in this release builds a dependency graph of all enabled workflows every 30 seconds and starts each run as soon as its upstream runs have finished. Previously, workflows started in fixed five-minute slots even when their inputs were ready earlier.

### Concurrency defaults

It starts no more than 64 runs at once by default. The limit can be changed with the `scheduler.max_parallel` setting up to 512. Each workflow can also set its own `max_parallel`, which defaults to 4.

### Backfills

Backfills are now planned by the scheduler like any other run, and are limited to 25% of the global concurrency limit so that they cannot starve live runs.

## Plugin Interface Version 2

This release implements RFC-0442, which defines typed plugin inputs and outputs. Plugins declare their input and output schemas in a manifest, and the server validates values before calling the plugin.

Plugins written for interface version 1 keep working through a compatibility layer until version 3.4. The compatibility layer adds about 8 milliseconds of overhead per plugin call.

## Audit Trail

The audit trail is now stable. It records every change to a workflow, every manual run, every secret access and every permission change. Audit records are kept for 400 days by default and can be exported to an external log store every 5 minutes.

Audit records are signed with a server key, so tampering can be detected. The signing key is rotated every 30 days.

## Secret References

Workflow files can now refer to secrets with the syntax `secret://vault-name/key`. The value is fetched at run time and never written to logs. Plain-text credentials in workflow files trigger a warning in this release and will be rejected from version 3.2.

## Performance

| Measurement | Orvanta 2.9 | This release |
|---|---|---|
| Start-up time, 5,000 workflows | 142 s | 38 s |
| Scheduler planning cycle | 11.2 s | 1.9 s |
| Median run start delay | 2 min 40 s | 4 s |
| Memory at idle | 3.1 GB | 2.4 GB |
| API p95 latency | 310 ms | 120 ms |

## Configuration Changes

### New settings

| Setting | Default | Purpose |
|---|---|---|
| `scheduler.max_parallel` | 64 | Global limit on runs started at once |
| `scheduler.plan_interval` | 30s | How often the dependency graph is rebuilt |
| `audit.retention_days` | 400 | Days that audit records are kept |
| `audit.export_interval` | 5m | How often audit records are pushed to an external store |
| `secrets.cache_ttl` | 120s | How long a fetched secret value is cached in memory |
| `api.rate_limit` | 600/min | Requests per minute per token |

### Changed defaults

The default worker heartbeat interval is now 10 seconds instead of 30 seconds, so failed workers are detected faster. Workers that miss three consecutive heartbeats are marked lost and their runs are rescheduled.

Log files now rotate at 256 MB instead of 1 GB, and the server keeps the 20 most recent files.

## API Changes

### Version 2 endpoints

This release adds the version 2 API under `/api/v2`. All version 2 endpoints return paginated results with a cursor, a default page size of 100 and a maximum page size of 1,000. Version 1 endpoints remain available, except the trigger endpoint listed under breaking changes, and will be removed in version 4.0.

### Rate limiting

API requests are now limited to 600 per minute per token. Requests above the limit receive status 429 with a `Retry-After` header. Service tokens used by the command-line tool are exempt from the limit.

### Webhooks

Outgoing webhooks now include a signature header computed with HMAC-SHA256, and are retried up to 8 times over 12 hours when the receiver does not respond with a success status.

## Security Fixes

| Advisory | Severity | Description |
|---|---|---|
| OSA-2026-014 | High | Workflow export could include secret values in plain text |
| OSA-2026-017 | Medium | Session cookies were not marked secure behind some proxies |
| OSA-2026-021 | Low | Error page revealed the server version string |

Administrators on 2.x who cannot upgrade immediately should apply the 2.9.6 patch, which contains the fix for OSA-2026-014.

## Upgrade Checklist

1. Read the breaking changes below and search your workflows for six-field cron expressions.
2. Back up the database and the configuration directory.
3. Archive run history older than 12 months if the run history table is large.
4. Stop all workers, then stop the server.
5. Install the new packages and start the server alone; the migration runs on first start.
6. Watch the migration log until it reports completion, then start the workers.
7. Check the audit trail page to confirm that new records are being written.

Rolling back after the migration requires restoring the database backup taken in step 2; there is no automatic downgrade.

## Breaking Changes

1. The `/api/v1/runs/trigger` endpoint is removed. Use `/api/v2/runs` with method POST.
2. Cron expressions with six fields, including seconds, are no longer accepted; it supports five-field expressions only.
3. The default timeout for a single task changed from 24 hours to 6 hours.
4. Workflow names must now be unique within a folder, not just within a project.
5. The `legacy_auth` setting is removed; installations using it must switch to token authentication before upgrading.

## Deprecations

- Plugin interface version 1 is deprecated and will be removed in 3.4.
- The XML export format is deprecated and will be removed in 3.2. Use the JSON export.
- The `run.priority` field is deprecated in favour of named queues.

## Fixed Issues

| Issue | Description |
|---|---|
| ORV-1182 | Runs stuck in "queued" after a database failover |
| ORV-1207 | Workflow editor lost unsaved changes when a session expired |
| ORV-1219 | Retry counter reset after a server restart |
| ORV-1240 | Audit export skipped records written during log rotation |
| ORV-1255 | Time zones ignored for monthly schedules |

## Known Issues

- ORV-1301: In this release, the dependency graph view in the web interface does not render graphs larger than 2,000 nodes. Workaround: use the command-line `orv graph export` command.
- ORV-1308: Backfills that span a daylight-saving change may start one run twice. A fix is planned for 3.0.2.
- ORV-1312: The plugin manifest validator rejects schemas that use the `oneOf` keyword.

## Support and Lifecycle

| Version | Released | End of support |
|---|---|---|
| 2.8 | March 2025 | 31 March 2027 |
| 2.9 | November 2025 | 30 November 2027 |
| 3.0 | September 2026 | 30 September 2028 |

Patch releases for this release will be published monthly, on the second Tuesday, until the end of support.

## Acknowledgements

Thanks to the 41 community contributors who submitted fixes for this release, and to the three customer design partners who tested the new scheduler in production from May 2026.
