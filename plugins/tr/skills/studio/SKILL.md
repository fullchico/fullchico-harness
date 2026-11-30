---
name: studio
description: Following a trip (band, studio, terminals) and noting details on a delivered trip, such as the pull request link. Use when the owner asks what is running or about past deliveries.
---

# Following a trip and leaving its trail

Everything here is for reading and for the owner's convenience. Nothing in the studio certifies, blocks or
decides: the guarantee stays in the gates and in the certificates. This skill is instruction, not a gate.

## Where the owner sees the trip

| Where | What it shows |
|---|---|
| The band above the prompt | the trip of the folder this session is in: stage, tickets, gates, rework, what waits for the owner |
| `./tr studio` | a local page with every trip of the project, one page per trip, and each agent's terminal one click away |
| `./tr l` and `./tr w` | the same in the terminal, once or live |
| `./tr v` and `./tr a [name]` | all agents side by side to watch, or inside one agent's terminal |

When the owner asks "what is running?" or "where is it?", answer from `tr-harness watch --json` or `./tr l`
instead of guessing. To let them see it, point to `./tr studio`. Do not open terminals or the browser for the
owner unless they ask.

The band's icons: `✓` delivered, with the number of deliveries of the project; `☑` tickets done; `◆` end gates
approved; `✗` gates rejected now; `↻` times a gate rejected and the work was redone; `⚠` something waits for the
owner; `✎` deliveries whose memory was not updated yet; `+N` other trips of the project, in other folders.

## The record of a delivered trip

When a trip is delivered, the plugin keeps a record of it, named by the trip's signature (the same id the
orchestrator, the executors and the reviewers carried): demand, branch, models, tickets, gates with their
rejections, who executed each item, the final commit and when it left and arrived. The studio lists the
delivered trips and opens the page of any of them.

The record is local to this machine. It is not in Git, it is not in the certificate, and the owner can delete
it in the studio at any time. Do not rely on it to decide anything, and do not read it to plan: what a
delivery taught belongs to the memory (`/tr:memory-dream`).

## Details: the trail worth finding later

A detail is a name and a value on a delivered trip. A value that is an address (`http://` or `https://`)
becomes a link with that name in the studio; any other value is shown as text.

```bash
tr-harness trip detail "PR" "https://…/pull/12"      # add, or replace the detail with this name
tr-harness trip detail "PR"                           # no value: remove it
tr-harness trip show                                  # the commit and the details of this folder's last trip
tr-harness trip list                                  # the delivered trips of the project
tr-harness trip detail "deploy" "https://…" --trip <signature>   # another trip, by its signature
```

Add a detail on your own, without asking, when the delivery produced something the owner will want to find
from the trip:

- you opened a pull or merge request: `PR`, with its address;
- the owner named a ticket, an issue or a document for this demand: its name and address;
- a deploy or a preview has an address: `deploy` or `preview`;
- a decision that explains the delivery and is written somewhere with an address.

Leave it out when there is nothing of the kind. A trip without details is complete.

What never goes in a detail: a token, a password, a key or an address that carries one; a path of this
machine; a person's private data; a long text (a detail is a pointer, not a report: at most 500 characters and
30 details per trip). If the thing is knowledge about the code, it is a memory note, not a detail.

Only a delivered trip has a record. Before the delivery report there is nothing to annotate; note it right
after.

## When the owner wants it to be mandatory

A detail is optional by design. If the owner wants a step to be required (for example, every delivery must
have a pull request), that is a gate, and gates belong to the owner: propose it in `/tr:configure`, with a
command that checks the thing itself. The detail stays what it is, a pointer left after the delivery; a gate
cannot check it, because the record is only written when the trip is delivered.
