# AMBRE -- MURMURE: WHAT MAY REACH A MEMBER

**Type:** Working note (study for five stories of the MVP, `ambre-roadmap.md`)
**Implementation:** design-only

> A working note, and not a specification. It declares no contract row and changes no code. It holds
> the nine answers the owner gave on 2026-12-29, and the reason of each. The page that draws them is
> `research/mockups/murmure-attention.html`.

## 1. THE FIVE STORIES, IN THEIR ORDER

1. A ring reaches every page of the suite.
2. A channel notifies of nothing.
3. Murmure has its sounds.
4. Do not disturb.
5. A message is forwarded.

## 2. THE NINE ANSWERS

| Question | Answer | Why |
| :--- | :--- | :--- |
| Where does a call answered from a document open? | Murmure, in a new tab | a call lives in the page that holds it, and the document stays as it was |
| Does a direct call ring during do not disturb? | no, and the caller reads why | a way to ring anyway would turn a wish into a negotiation |
| What do the others see of do not disturb? | a moon beside the name, and no hour | an hour would tell a whole space when a member sleeps |
| May the relay learn the hours? | yes: the end of a pause and the two daily hours, and the dialog says so | the next section |
| Does a mention count in a channel set to nothing? | yes, as a quiet badge | the member finds it when they look |
| When does a message sound? | when it notifies, and at no other time | one rule to understand |
| Is the volume kept per device? | yes, and the two switches follow the account | a phone and a desk have other speakers; no sound for a call is a choice of the person |
| Does a forward name a private channel it left? | no, it says "from another conversation" | the name of a private channel never leaves it |
| May a forward carry a word of the member? | yes, one line above it | the forwarded text itself does not change |

## 3. WHAT THE RELAY LEARNS

A push carries no body (`PUSH-027`), and each push shows a notification (`PUSH-028`). So a device
with every page closed cannot hold a push back. The relay alone can, and it needs the hours for that.
The rest of do not disturb stays sealed, and the others learn of the moon as they learn a presence.

The boundary table of `ambre-spec-zero-knowledge.md` gains a line with the story.

## 4. ONE RULE FOR EVERY MESSAGE ON THE PAGE

The owner ruled on 2026-12-29 that a message shows only when something is lost or the user can act.
A page therefore says nothing when a call was answered on another page: its ring leaves.
