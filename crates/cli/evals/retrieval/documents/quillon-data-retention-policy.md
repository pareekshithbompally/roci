# Quillon Payments Data Retention Policy

## Purpose

This policy sets how long Quillon Payments keeps each kind of data, where it is stored, and how it is deleted at the end of its retention period. It applies to all systems, including backups, analytics copies and files held by suppliers. Policy number DRP-012, version 4, effective 1 July 2026.

## Principles

- Keep data only as long as there is a legal or business need.
- Apply the shortest retention period that meets the need.
- Delete or anonymise data at the end of the retention period, including in backups when they expire.
- Record every exception in the retention exceptions register.

## Transaction Data

### Retention period

Authorisation and settlement records are kept for 7 years from the date of the transaction, to meet financial record-keeping obligations.

### Storage

Records older than 18 months are moved from the live ledger to the archive store, where they can be searched but not changed.

### Deletion

After 7 years, records are deleted in a monthly batch run. Aggregated statistics that cannot identify a cardholder or merchant may be kept indefinitely.

## Card Data

### Retention period

Full card numbers are never stored outside the token vault. Tokens are kept for as long as the merchant keeps the card on file, and for a maximum of 13 months after the last transaction using that token.

### Storage

The token vault is the only system allowed to hold full card numbers. Logs, tickets and analytics copies must contain masked card numbers only, showing at most the first 6 and last 4 digits.

### Deletion

Expired tokens are purged weekly. The purge job reports the number of tokens deleted to the security office every month.

## Merchant Data

### Retention period

Merchant onboarding records, including identity checks, are kept for 5 years after the merchant relationship ends.

### Storage

Onboarding documents are held in the compliance document store. Copies must not be kept in email or shared drives.

### Deletion

Deletion is triggered 5 years after the account closure date recorded in the merchant system.

## Customer Support Data

### Retention period

Support tickets and chat transcripts are kept for 3 years from the date the ticket is closed. Call recordings are kept for 12 months.

### Storage

Recordings are stored in the contact centre platform. Transcripts are stored in the ticketing system.

### Deletion

Tickets and recordings are deleted automatically by the ticketing and contact centre systems at the end of their retention periods.

## Logs and Monitoring Data

### Retention period

Application logs are kept for 90 days. Security logs, including access and authentication logs, are kept for 2 years. Audit logs of permission changes are kept for 7 years.

### Storage

Logs are shipped to the central log store within 5 minutes of being written.

### Deletion

The log store deletes expired logs every night.

## Employee Data

### Retention period

Personnel files are kept for 6 years after employment ends. Unsuccessful job applications are kept for 6 months after the recruitment decision.

## Backups

Backups expire after 35 days. Data deleted from a live system remains in backups until those backups expire; restored backups must be re-checked against this policy before use.

## Legal Holds

When litigation or an investigation is expected, the legal team may place a legal hold. A legal hold suspends deletion for the data it covers until the legal team lifts it. Holds are reviewed every 6 months.

## Responsibilities

| Role | Responsibility |
|---|---|
| Data protection officer | Owns this policy and approves exceptions |
| System owners | Configure retention in their systems |
| Security office | Checks deletion reports quarterly |
| Legal team | Places and lifts legal holds |
