# AMBRE -- THE SCREENS BEFORE THE HOME: SIGN IN, PASSPHRASE, RECOVERY

**Type:** Working note (UX study of the screens a person sees before the home of Ambre)
**Date:** 2026-12-09. **Code read:** the branch `ccr-41109845-w10-signin` on that day, not run.
**Mockup:** `research/mockups/signin.html`, which draws each state of section 3 and each decision
of section 6. It takes the tokens, the phone frame and the control strip of
`research/mockups/launcher.html`.

> A working note, and not a specification. The rows follow in
> `specs/1-Foundations/ambre-spec-launcher.md`, `CHROME-545` to `CHROME-571`, as `unimplemented`
> rows bound to the `The sign-in and passphrase screens follow their mockup` Story
> (`ambre-roadmap.md` MVP). Where this note and the spec disagree, the spec wins.

## 1. WHAT THE SCREENS SHOW TODAY

The code of `crates/ambre-app/src/landing.rs`, `keys_gate.rs`, `account.rs` and `signin.rs`, read
on 2026-12-09:

| Part | Today | What it costs the person |
|---|---|---|
| sign-in panel | the word Ambre, a tagline, one provider button | sound, but a new person does not learn that no sign-up form exists |
| account creation | none on this screen: a provider vouches for the account (`SRV-319`) | a new person looks for a Create account link |
| keys gate | a heading, the account name, a note, one or two fields named by a placeholder, an alert line, the action, a sign-out | a placeholder vanishes as the person types, so the field loses its name |
| setup | one passphrase, twice; the recovery words follow in a modal | nothing says that a second step comes |
| recovery words | an ordered list of 24 words and one button | the button closes on a single press, words read or not |
| unlock wait | the button turns unavailable | the derivation takes up to 2 s on a phone, and nothing says why |
| a refused return | the panel shows again, with no word (`CHROME-101`) | the person presses the same button, not knowing why they are back |
| a kept session the relay refuses | the panel shows again, with no word (`SRV-326`) | the same |
| a relay down at boot | the worker retries in the background (`SRV-331`) | the panel shows a button that cannot work |

The rules of the gate hold, and this study keeps them: the passphrase leaves its field at the
submission (`CHROME-100`), each face names the account (`CHROME-144`) and offers a sign-out
(`CHROME-142`), the words show once (`CHROME-099`). What fails is the guidance around them.

## 2. WHAT EACH SCREEN MUST ANSWER

| Screen | The question of the person | The answer on screen |
|---|---|---|
| sign in | How do I get in, and do I need an account first? | one provider button; one line says that the first sign-in creates the account |
| first passphrase | What is this second secret, and what comes after it? | step 1 of 2, the next step named, and why nobody can reset it |
| recovery words | What do I do with these words? | 24 numbered words, shown once, with Print; then two of them typed back |
| unlock | Am I in the right account, and what do I type? | the account the provider named, one field, the way out of a wrong account |
| recovery | I forgot the passphrase: is everything lost? | the words open the same account under a new passphrase; the documents stay |
| a failure | What went wrong, and what do I do now? | one line in the words of the failure, and the one action that follows |

## 3. THE STATES

Each state is one value of `?state=` in the mockup. `?prov=` picks the way in: `google`, `org` or
`dev`. `?dev=` picks the screen and `?theme=` the theme.

| `state` | When it shows | What it shows |
|---|---|---|
| `boot` | the way in and the kept session are not known yet | the mark and a spinner, no button (`CHROME-045`, `CHROME-563`) |
| `signin` | no session | the provider button, the creation line, the guarantee line |
| `leaving` | the provider button was pressed | the button names the wait |
| `returning` | the page booted on a provider return | Signing you in, while the worker exchanges the code |
| `refused` | a return was dropped, or carried an error | the panel, under a line that says the sign-in did not finish |
| `expired` | the relay refused the kept session at boot | the panel, under a line that says the session on this device ended |
| `offline` | the renewal at boot failed for another reason | Cannot reach the server, the next try, Try now |
| `setup` | a provider account owes its keys | the account, step 1 of 2, two passphrase fields, Continue |
| `setup-weak` | the worker refused the passphrase under the floor | the words of the refusal under the fields (`ZK-036`) |
| `words` | the setup succeeded | step 2 of 2, the 24 numbered words in the modal over the list, Print, Continue |
| `words-check` | Continue on the words | two places drawn at random, two fields, Done |
| `words-bad` | a typed word does not match | the place that does not match, the modal kept |
| `unlock` | a provider account holds its keys, on a new device | the account, one passphrase field, the recovery link |
| `unlock-busy` | the unlock waits on the worker | Unlocking, and why it is slow |
| `unlock-wrong` | the worker refused the passphrase | its words under the field, and the Caps Lock line |
| `recover` | the recovery link was pressed | the words field, a new passphrase twice |
| `recover-bad` | the worker refused the words | the place of the unknown word, marked in the field, the words kept (`ZK-043`, `CHROME-569`) |

A reload of a device that keeps its session reaches the home with no face: the kept record holds
the seed (`ambre-spec-session.md`, `SRV-323`). The unlock is for a new device, or after a sign-out.

The passphrase form of the avatar menu (`CHROME-145`) shows inside a session, so this study leaves
it out. It takes the same field and the same alert line.

## 4. THE ZERO-KNOWLEDGE CONSTRAINT

| Fact on the screen | Who knows it | Where it comes from |
|---|---|---|
| the name and the address of the account | the relay, in the clear | the provider vouched for both (`CHROME-144`) |
| the passphrase | the device alone | the field, read once at the submission (`CHROME-100`, `ZK-012`) |
| the recovery words | the device alone | the worker shows them once; the recovery form reads them once |
| the strength of a passphrase | the Sync worker alone | the estimator answers a refusal, never a figure (`ZK-036`) |
| why a return was dropped | the tab alone | the state in its own session storage (`CHROME-101`) |
| the place of an unknown recovery word | the device alone | the worker checks the words before it derives a key (`ZK-043`, `CHROME-569`) |
| a language picked before the session | the device, then the sealed settings | the boot hint, then the settings document (`SETTINGS-058`, `CHROME-571`) |

Two consequences shape the design. No field is read before its submission, so no strength meter
runs as the person types: the estimator lives in the worker, and a meter on the page would read
the passphrase at each keystroke. And no control copies the words to a clipboard or a file: a clipboard
syncs to other devices, and a download lands in a folder that a backup sweeps. Print stays: paper
is offline. The user name field shows what the relay already holds, and sends nothing: the setup
carries the passphrase alone (`CHROME-144`).

## 5. ACCESSIBILITY

| Point | Decision |
|---|---|
| field names | a visible label above each field (`CHROME-550`). A placeholder vanishes as the person types |
| the alert line | one line per face, `role=alert`, named by each field as its description (`CHROME-131`) |
| focus after a refusal | the field the refusal names, emptied, or kept for the recovery words (`CHROME-559`) |
| the Show control | a button with `aria-pressed`, named Show or Hide the passphrase (`CHROME-551`) |
| Caps Lock | one line under the focused field (`CHROME-552`); it reads the key, never the text |
| the wait | the button names it; one status line says why, read once (`CHROME-558`) |
| the words | an ordered list, so a screen reader reads each number with its word (`CHROME-553`) |
| a refused word | the line names its place, never the word, since a screen reader speaks the line (`CHROME-569`) |
| the user name field | read-only, named Account address; it takes a Tab stop, as a field a person may copy from |
| the language picker | a labelled select at the foot of each panel (`CHROME-570`) |
| the modal | focus trapped; Escape and the backdrop do not close it (`CHROME-137`) |
| touch | each field and each button 44 px tall on a desktop, 48 px on a phone |
| contrast | each text 4.5:1 in both themes; the hint takes the muted ink, never the faint one (`CHROME-556`) |
| motion | the spinners stop under reduced motion |

## 6. DECISIONS

| # | Decision | Reason |
|---|---|---|
| D1 | One column under the Ambre mark, a card on a desktop, the full screen on a phone; no header | no session exists, so the avatar menu and the navigation have nothing to show (`CHROME-507`) |
| D2 | No sign-up form. The panel says that a first sign-in creates the account | the relay creates no account a provider does not vouch for (`SRV-319`) |
| D3 | One line on the panel states the guarantee: the server reads no document and never receives the passphrase | a person meets the promise of Ambre here first (`ZK-001`, `ZK-012`) |
| D4 | The setup names its step: 1 of 2, then the recovery words | the words then come as a planned step, not a surprise |
| D5 | A visible label and a Show control on each passphrase field | a long passphrase of four words is typed blind otherwise; the text stays in the field |
| D6 | No strength meter as the person types; a hint, then the verdict of the worker | the estimator lives in the worker, and a meter would read the field at each keystroke (`CHROME-557`) |
| D7 | The unlock wait names itself and says why it is slow | the derivation takes up to 2 s on a phone by design; an unexplained wait reads as a fault |
| D8 | Caps Lock is named under the focused field | the first cause of a wrong passphrase, and the line reads the key alone |
| D9 | The recovery words are numbered and offer Print, never Copy or Download; the modal closes once two words drawn at random are typed back | the order is part of the secret; paper is offline, a clipboard and a download are not; a typed word proves the copy, where a tick proved nothing. The spec keeps no tick (R4) |
| D10 | The recovery takes one field for the 24 words | a paste works, and the keyboard crosses one Tab stop, not 24 |
| D11 | A dropped return, an ended session and an unreachable relay each say so on the panel | today each returns the person to the panel with no word |
| D12 | An unreachable relay at boot offers Try now and no sign-in button | the session is not lost, and a new sign-in needs the same relay |
| D13 | The development panel carries a band in the danger colour | a name alone signs in there; a reader of a screenshot must not mistake it for a release |
| D14 | The primary action alone takes the accent; the recovery and the sign-out are links | one action per face, as on the home (`research/ambre-launcher-study.md`, D18) |
| D15 | The address of the account is a read-only field marked as the user name | a password manager files the passphrase under the right account (R1) |
| D16 | A language picker sits at the foot of each panel | a first visit reads the browser language, which may not be the person's (R6) |

## 7. RULINGS OF THE OWNER, 2026-12-09

The owner reviewed the mockup on 2026-12-09 and ruled on the six open questions.

| # | Question | Ruling |
|---|---|---|
| R1 | A user name field for a password manager? | yes: a read-only field of the address, marked as the user name, beside a passphrase marked as current on the unlock and new on the setup. It sends nothing (`CHROME-566`, `CHROME-567`). The test of `CHROME-144` then looks for a field the person types in |
| R2 | The words of a wrong passphrase? | they name the passphrase alone: "Unlock failed: incorrect passphrase". A corrupt account keeps its own refusal (`CHROME-568`) |
| R3 | Which recovery word is wrong? | the refusal carries its place, and the form marks that word. The check runs on the device (`CHROME-569`) |
| R4 | A check of the words before Done? | the person types back two words drawn at random by their place; only a match closes the modal (`CHROME-555`, `CHROME-565`). The tick goes: no rule needs it |
| R5 | A print of the words? | allowed: a Print action prints the words alone. Copy and Download stay refused (`CHROME-554`, `CHROME-564`) |
| R6 | The language before the session? | a first visit takes the browser language; the foot of the panel offers a picker, and the pick joins the settings once signed in (`CHROME-570`, `CHROME-571`) |

## 8. OPEN QUESTION, SETTLED

1. **Telling a pick from a written hint.** The pick of R6 crosses the provider round trip in the
   boot hint, the one store that outlives it. The hint carries the theme and the language alone
   (`SETTINGS-028`). Settled on 2026-12-09: a pick also writes a record in the storage of the tab,
   and only that record becomes a change once the session holds (`SETTINGS-064`). A hint the client
   wrote back carries no record.
