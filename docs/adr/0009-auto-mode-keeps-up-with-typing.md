# 9. Auto mode keeps up with typing

- Status: accepted; its word decision is extended by
  [ADR 0010](0010-auto-mode-reads-punctuation-keys.md) for words with punctuation
- Date: 2026-10-31
- Changes part of [ADR 0008](0008-auto-mode-replays-the-keys.md): a key typed before a fix goes out
  no longer cancels it.

## Context

The maintainer used the FR-8.3 test build for a day of ordinary typing. Four things came up:

- **Typing straight on after a wrong word cancelled its fix.** A fix takes about a tenth of a
  second: the text before the cursor is read, the keyboard switched, then the keys sent. ADR 0008
  let any key typed meanwhile cancel the fix, and at normal speed the next word's first letter
  usually comes sooner. The word stayed wrong, and the keyboard was often switched by then, so the
  next word came out half in each language.
- **With Caps Lock on, words came out as nonsense.** The keyboard hook read Caps Lock with
  `GetKeyState`, on its own thread. A thread that gets no keyboard input never has its view of
  the toggle updated, so it always read "off". Words typed in capitals were then fixed as if
  typed in small letters, and the screen check let them through because it ignored case. Asking
  Windows directly (FR-8.2's way, with `ToUnicodeEx`) showed the Arabic (101) keyboard ignores
  Caps Lock, so the damage came from words that were meant as English capitals.
- **`ه` typed for `i` wasn't fixed, even with the shortest word set to 1.** The F8 rule keeps any
  word its own pack knows, and the Arabic pack has `ه` (rank 3,395).
- The maintainer asked for Caps Lock to be **their choice**.

## Decision

- **Keys typed while a fix is on its way go out with it.** After a Space that gets a fix, the
  engine takes the next word's keys as typed on the fix's keyboard, and notes which keyboard each
  one was actually typed on. Before sending, Miftah asks the engine what was typed since:
  - The screen check accepts the word followed by those keys, or by the start of them, since the
    app may not have drawn the last ones yet.
  - One `SendInput` deletes the word, its space and those keys. It then types the word's keys, a
    space and the same keys again, all on the new keyboard. What the user goes on typing lands
    after it, on that keyboard.
  - A carried key must type as many characters on both keyboards: `b` types `لا` on Arabic.
    The hook notes the keyboard when it sees the key, but an app that reads the key only after a
    switch (Miftah's, or the user's Alt+Shift) types it on the other keyboard. The Backspaces
    could then be off by one, so such a key (`b`, and Shift with `b`, `g` or `t` on Arabic)
    lets the fix go, whichever keyboard it was seen on.
  - Shift alone, held for the next word's capital, is waited out, up to 250 ms, before sending.
    The keys typed meanwhile are carried. Ctrl, Alt or Win held is the user doing something else
    (a shortcut, Alt+Shift, the Start menu): the fix is let go at once.
  - Right before sending, the app must still have the new keyboard; one switched back
    meanwhile lets the fix go.
  - Anything else typed before the fix goes out (a Backspace, a second Space, a click, another
    shortcut, a key that types a mark) still lets it go, as ADR 0008 says. The word typed meanwhile then shows as it was
    typed. If it's all on one keyboard, it goes on as any word; if the keyboard switched halfway
    through it, it's skipped.
  - The check afterwards looks for the new word and the retyped keys at a word start. Once more
    is typed, it stops looking: everything went out in one batch, ahead of the new keys. If the
    check fails, the word typed after it is skipped, as what shows is unknown.
- **Caps Lock is read from the app being typed in.** Right before a fix, Miftah's worker thread
  briefly shares the input state of the focus window's thread (`AttachThreadInput`) and reads the
  toggle there. Where Windows reports no focus window, it reads the window in front. If it
  can't (an app running as administrator), the state counts as unknown.
  The hook no longer reads Caps Lock at all; pressing it still ends the word.
- **A Caps Lock setting:** "Pause while Caps Lock is on", on by default. On, a fix with Caps Lock
  on or unknown is left as typed. Off, it's carried out as the keys typed it, in small letters.
- **Capitals count on screen.** A Latin letter must show in the case its keys typed. The
  exception is a word's first letter, which may differ (Word's `AutoCorrect` capitalizes
  sentences). Every letter may differ only while Caps Lock is on and the pause is off. A
  misread Caps Lock therefore can't let a word typed in capitals be fixed.
- **A known word is fixed when its other reading is far more common:** at least 1,000 times by
  rank, each rank counted from 1, so the list's most common word (rank 0) is no exception. Measured on the shipped packs, only words of three letters or fewer reach that, and they
  are slips:
  - English to Arabic: `lk` → `من`, `td` → `في`, `ig` → `هل`;
  - Arabic to English: `ه` → `i`, `ش` → `a`, `فخ` → `to`, `صاغ` → `why`.

  At 100 times, real English words would flip (`uk` → `عن`, `md`); at 50, `id` → `هي`.

## Consequences

- Fast typing no longer costs fixes. A fix still takes the same tenth of a second, and keys typed
  meanwhile appear in the old layout until it lands. In a slow app, they flicker into the new one.
- The microsecond gap between the last check and `SendInput` remains: a key that lands exactly
  there is deleted in place of a character of the word. That can happen only at that instant, and
  the check afterwards stops.
- With the pause on, Auto mode never touches a word while Caps Lock is on. Turned off, English
  capitals whose letters also spell a known Arabic word become Arabic, which is what the pause
  is for.
- `AttachThreadInput` runs once per fix, on the worker thread, for a few microseconds. Attaching
  resets the app's view of its keys to the current state; a Shift+letter the app hadn't read at
  that instant could come out lowercase, which the manual checks watch for. It can't change how
  many characters are deleted: that count is the word the screen check found, plus one for each
  carried key, and a carried key types one character on both keyboards, whichever one the app
  read it on. A third installed keyboard, reached with Alt+Shift in the moment between the check
  that the app still has the new keyboard and the send, remains a risk; any switch before that
  check lets the fix go.
- Real but rare Arabic words flip to far more common English ones: `فخ` (trap) → `to`, `صاغ`
  (formulated) → `why`. Adding them to My words keeps them; the shortcut's undo (FR-8.4) does
  that in one step.
- Arabic words in the packs are looked up normalized, so `ة` matches `ه`. With the new rule,
  `mg` (rank 23,075) becomes `ةل`, read as `هل`. Checking where `ة` may appear belongs to the
  packs' normalization, and is left for later.
