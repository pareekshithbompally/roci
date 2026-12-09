# Engineering Onboarding Checklist: Corvane Infrastructure Group

## How to Use This Checklist

This checklist is for new engineers joining the Corvane infrastructure group. Work through it with your onboarding buddy. Each phase has a target completion time; tell your manager if something blocks you for more than two days.

## Before Day One

Your manager and the IT team complete these steps before you arrive:

- [ ] Laptop ordered and enrolled in device management.
- [ ] Accounts created for email, chat, the code host and the ticket tracker.
- [ ] Onboarding buddy assigned and introduced by email.
- [ ] Desk booked for the first two weeks at the Northgate office, level 4.

## Week One

### Access

1. Set up multi-factor authentication on all accounts on your first morning.
2. Request read access to the platform's SQL console through the access portal; approval takes up to 1 working day.
3. Request membership of the `infra-eng` group. Production access is not granted in week one.

### Development environment

1. Install the toolchain with the bootstrap script in the `infra-dev-setup` repository.
2. Run the local test suite; it should take about 12 minutes on a standard laptop.
3. Make a first small change, such as fixing a typo in the documentation, and take it through code review.

### Learning

- Read the platform architecture overview.
- Read the incident process and the on-call handbook.
- Attend the weekly architecture forum on Thursday at 15:00.

## Weeks Two to Four

### Shadowing

Shadow the on-call engineer for at least two full shifts. You do not carry the pager during shadowing, but you join every incident channel the on-call engineer joins.

### First project

Your manager assigns a starter project sized at about three weeks of work. Starter projects are chosen so that they touch the ingestion, storage and query parts of the platform at least once.

### Production access

Production access is requested at the end of week three. You must have:

| Requirement | Evidence |
|---|---|
| Security training completed | Certificate in the learning system |
| Data handling training completed | Certificate in the learning system |
| Two on-call shifts shadowed | Buddy sign-off |
| Production access request approved | Approval from manager and platform lead |

Production access is time-limited and must be renewed every 180 days.

## Months Two and Three

### Joining on-call

New engineers join the on-call rotation as secondary after 8 weeks and as primary after 12 weeks. Before becoming primary, you must lead one game-day exercise with your buddy observing.

### Probation review

The probation review happens at the end of month three. Your manager collects feedback from your buddy and two other colleagues. The review covers technical work, collaboration and on-call readiness.

## Useful Contacts

| Need | Contact |
|---|---|
| Laptop or account problems | IT service desk, ext. 3300 |
| Access requests stuck for more than 2 days | Platform service desk |
| Questions about pay or leave | People desk |
| Anything else | Your onboarding buddy |

## Feedback

At the end of your first 90 days, fill in the onboarding survey. The survey takes about 10 minutes and the results are used to update this checklist every six months.
