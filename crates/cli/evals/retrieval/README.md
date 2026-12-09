# Retrieval eval corpus

A synthetic corpus for measuring document search quality: given a question, does search return the passage that answers it? It is meant for comparing search variants such as sentence-cut passages, Markdown-structure passages, a "document › section" header on each passage, and a reranker.

Everything is fictional: companies, products, places, people and IDs are invented.

## Layout

- `documents/*.md`: 30 Markdown documents (handbooks, policies, specs, contracts, runbooks, release notes, meeting notes, FAQs, research notes). Each has one `#` title, `##` sections, some `###` subsections, lists and tables. There are 6 long (8,000–14,000 characters), 14 medium (2,500–6,000) and 10 short (600–2,000) documents.
- `queries.toml`: 150 labelled questions.

## Hard cases built in

- **Pronoun/context**: the entity is named only in the title or first section; later sections say "the company", "it", "the platform", "this release".
- **Near-duplicates**: look-alike pairs with different numbers (Ferrowind travel policy 2025 vs 2026, Pellwick returns EU vs US, Vantor X1 vs X2 spec sheets).
- **Section-scoped facts**: one term with different values in different sections (for example "limit" in Expenses, Travel, Equipment and Conduct; "notice" across contract clauses; retention periods per data class).
- **Tables**: answers that exist only in a table row.
- **IDs and exact terms**: invoice, SKU, RFC, error, part and contract codes.
- **Cross-document facts**: answers that need two documents.

## Query schema

```toml
[[query]]
id = "exact-01"
kind = "exact"
ask = "What amount is due on invoice INV-2291?"
keywords = "INV-2291 amount due"

[[query.answer]]
doc = "kestrelline-billing-faq.md"
span = "INV-2291 is due on 14 March for 4,820 credits"
```

`keywords` is the agent-style form of each question: the 2–6 word query an AI agent would type into a document search tool, written from the question alone (IDs and names kept, no words from the answer). The eval runs both forms, so it measures whole questions and the short queries the agent actually sends.

## Kinds

| Kind | Count | Meaning |
|---|---|---|
| exact | 25 | The question contains the ID or exact term literally |
| paraphrase | 30 | The question uses different words from the answer |
| section | 20 | The question names or implies a section; the same term has other values elsewhere in the document |
| pronoun | 20 | The question names the entity; the answering passage only says "it", "the company" and so on |
| table | 20 | The answer is in one table row |
| multi | 15 | Two answers, from two different documents |
| absent | 20 | On-topic question that no document answers; no answers listed |

## Labelling rules

- `span` is copied verbatim from the named document: exact characters, case and punctuation.
- A span is 20 to 160 characters and does not cross a line break.
- A table span is text from inside one table row.
- A span identifies its answer: it is specific enough not to match generic text, and no span appears in any other document.
- `multi` queries have exactly two answers from two different documents; `absent` queries have none.
- Ids are `kind-NN`, numbered from 01 within each kind.
