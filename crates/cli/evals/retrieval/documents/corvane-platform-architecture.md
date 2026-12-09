# Corvane Data Platform: Architecture Overview

## Overview

The Corvane Data Platform is the shared event and analytics backbone operated by the Corvane infrastructure group. Corvane collects telemetry from field devices, web applications and partner feeds, stores it in tiers, and exposes it to analysts and services through a SQL query engine and a streaming API. This document describes the architecture as of version 4.2, approved by the architecture board in October 2026.

Owners: infrastructure group, platform lead Imre Szalanta. Reviewers: security office, data governance board.

## Design Goals

The platform is built around four goals:

1. Accept every event once, even when producers retry.
2. Keep recent data fast and old data cheap.
3. Give every team the same access model, whatever the source.
4. Recover a full region without data loss beyond a few minutes.

It deliberately does not provide transactional updates to stored events. Corrections are written as new events that supersede old ones, and the query engine resolves the latest version at read time.

## Ingestion

### Producers and protocol

Producers send events over HTTPS or over the binary stream protocol on port 7443. Each event carries a producer ID, a schema ID and a client-generated event key. The ingestion gateway rejects events larger than 256 KB with status code 413.

### Throughput

Each partition accepts up to 48,000 events per second at the 99th percentile event size. Topics start with 12 partitions and can be expanded to 96 without downtime. Expanding beyond 96 partitions requires a maintenance window because consumer groups must be rebalanced by hand.

### Deduplication

The gateway stores event keys for 72 hours in a deduplication index. An event whose key is already in the index is acknowledged but not written again. Producers that retry after more than 72 hours may create duplicates, which the query engine collapses only if the events also share a timestamp to the millisecond.

### Schema registry

Every schema is registered before first use. Breaking changes to a schema need a new schema ID; additive changes, such as a new optional field, keep the same ID and increase its minor version. The registry keeps every version forever.

## Storage

### Tiers

The platform stores data in three tiers:

| Tier | Medium | Retention | Typical query latency |
|---|---|---|---|
| Hot | NVMe on query nodes | 14 days | under 2 seconds |
| Warm | Columnar files on block storage | 180 days | 5 to 20 seconds |
| Cold | Compressed archive on object storage | 7 years | minutes, restore needed |

Data moves from hot to warm every night at 02:00 UTC. Data moves from warm to cold on the first day of each month. Cold data is restored on request through the archive console, and a restore of up to 1 TB is normally completed within 6 hours.

### Compaction

Warm-tier files are compacted every 6 hours into files of about 512 MB. Compaction also applies superseding events, so a corrected record shows only its latest version in the warm tier after the next compaction run.

## Query Engine

### Interfaces

Analysts query it through the SQL console and through notebook connectors. Services use the query API with a service token. The engine supports standard SQL with extensions for time-bucketing and for reading superseded versions when an audit needs them.

### Timeouts and concurrency

Interactive queries time out after 300 seconds. Scheduled queries time out after 3,600 seconds. Each team may run 20 concurrent interactive queries and 5 concurrent scheduled queries; queries above these numbers wait in a queue for up to 10 minutes before they are cancelled.

### Caching

Results of identical queries are cached for 15 minutes. The cache is keyed by the query text, the caller's access scope and the newest partition watermark, so cached results never show data a caller is not allowed to see.

## Security

### Encryption

Data is encrypted at rest with AES-256 in every tier. Encryption keys are rotated every 90 days, and old keys are kept in the key vault until all data written under them has expired. All traffic between components uses mutual TLS with certificates that expire after 30 days and renew automatically after 20.

### Access model

Access is granted to groups, never to individual users. Each dataset has an owner group, a reader group and an optional restricted-columns policy. Columns tagged as personal data are masked for every group except those listed in the dataset's personal-data policy.

### Auditing

Every query, export and permission change is written to the audit log, which it keeps for 400 days. The security office reviews exports of more than 1 million rows every week.

## Limits and Quotas

| Resource | Default quota | Maximum on request |
|---|---|---|
| Topics per team | 40 | 200 |
| Partitions per topic | 12 | 96 |
| Hot-tier storage per team | 2 TB | 10 TB |
| Daily export volume | 50 GB | 500 GB |
| Service tokens per team | 25 | 100 |
| Saved dashboards per team | 300 | 1,000 |

Quota increases are requested through the platform service desk and are normally approved within 3 working days.

## Deployment

### Regions

It runs in two active regions, North Delta and Southreach, with a third standby region, Eastmarch, that receives replicated data but serves no traffic. Producers write to the nearest active region; both active regions accept writes and replicate to each other.

### Release process

Platform components are deployed with a canary process. A new version first runs on 5 percent of query nodes for 24 hours. If error rates and latency stay inside the release guardrails, the rollout continues to 50 percent and then to all nodes over the next 48 hours. Releases are frozen from 15 December to 5 January each year.

### Capacity

Each active region runs 64 query nodes and 18 ingestion gateways at normal load. Autoscaling adds query nodes when average CPU stays above 70 percent for 10 minutes and removes them when it stays below 30 percent for 30 minutes.

## Monitoring

### Service level objectives

| Objective | Target | Measurement window |
|---|---|---|
| Ingestion availability | 99.95% | 30 days |
| Query availability | 99.9% | 30 days |
| Ingestion-to-query freshness | under 90 seconds | 95th percentile, daily |
| Scheduled query success | 99.5% | 7 days |

### Alerting

Alerts page the on-call engineer when freshness exceeds 5 minutes for more than 10 minutes, when ingestion error rates exceed 1 percent, or when any region loses more than a quarter of its query nodes. Lower-priority alerts are posted to the platform channel and reviewed every working morning.

## Disaster Recovery

### Objectives

The recovery point objective is 15 minutes and the recovery time objective is 4 hours for a full region loss. Cross-region replication lag is normally under 40 seconds.

### Failover procedure

Failover is a manual decision made by the incident commander together with the platform lead. Once approved, DNS for the failed region is pointed at the surviving active region and the standby region in Eastmarch is promoted to active within 2 hours. The procedure is rehearsed every quarter; the last rehearsal, in September 2026, completed full failover in 2 hours 41 minutes.

### Backups

In addition to replication, the warm tier is snapshotted daily and snapshots are kept for 35 days. Snapshots are stored in a separate account that platform engineers cannot delete from.

## Data Governance

### Dataset registration

Every dataset must be registered in the catalogue with an owner group, a description, a data classification and a retention class before it can be queried by other teams. Unregistered datasets are visible only to their owner group.

### Deletion requests

Requests to delete a person's data are processed within 25 days. Because stored events cannot be updated, the platform writes a tombstone event and the next compaction removes the person's records from the warm tier. Cold-tier archives are rewritten in a quarterly purge run.

## Known Limitations

- It cannot join hot-tier and cold-tier data in one query; cold data must be restored to the warm tier first.
- Schema IDs cannot be renamed after registration.
- Exports are limited to CSV and Parquet formats.
- The streaming API delivers events at least once, so consumers must handle duplicates.

## Glossary

- **Watermark**: the newest event time for which a partition is complete.
- **Superseding event**: an event that replaces an earlier event with the same business key.
- **Restricted columns**: columns hidden or masked unless a policy grants access.
