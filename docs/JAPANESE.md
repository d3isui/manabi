# Japanese: N5 to N1

One course per JLPT level, each `requires` the one before, so they share a
review queue. All five levels, N5 to N1, are written.

The JLPT publishes no official word or kanji lists. Coverage is checked
against the open lists the N5 and N4 courses used: words from
open-anki-jlpt-decks (MIT, built on Jonathan Waller's lists), kanji from the
`jlpt_new` levels in kanji-data (MIT). Both are about the old test's lists
adjusted for the new one, so they are a guide, not a contract: a word the
list puts at N3 that a later level needs more goes later, and the reverse.

| Course | New kanji | New words | Grammar | Mock exam pass mark |
|--------|-----------|-----------|---------|---------------------|
| ja-n5  | 103       | ~720      | 55      | 80 / 180            |
| ja-n4  | 145       | ~630      | 61      | 90 / 180            |
| ja-n3  | 366       | 1,592     | 79      | 95 / 180, 19 in each section |
| ja-n2  | 370       | 1,235     | 93      | 90 / 180, 19 in each section |
| ja-n1  | 576       | 947       | 65      | 100 / 180, 19 in each section |

## What changes from N3

- **Three scoring sections.** From N3 the JLPT scores Language Knowledge
  (vocabulary and grammar), Reading and Listening separately, each out of 60
  with a minimum of 19. Grammar and reading still share one timed paper, so
  the mock's scoring takes single parts: `"from": ["grammar", "composition",
  …]` as well as whole timed sections.
- **Lessons get bigger.** N3 roughly triples the vocabulary of N4. Lessons stay
  at about ten words, grouped by topic, so there are about 210 of them; the
  suggested path interleaves them with kanji and grammar as before.
- **Reading grows up.** Texts move from notes to essays, emails, articles and
  brochures (the N3 paper has passages up to about 550 characters and an
  information search of about 600).
- **A new listening format.** N3 adds 概要理解 (overall understanding): a
  monologue with the question asked only at the end and the four choices
  spoken, not printed.

## N3 mock exam (paper format)

| Paper | Minutes | Parts (questions) |
|-------|---------|-------------------|
| Language Knowledge (Vocabulary) | 30 | kanji reading 8, writing 6, words in context 11, same meaning 5, using the word 5 |
| Language Knowledge (Grammar) and Reading | 70 | grammar 13, sentence building 5, grammar in a text 5; short texts 4, mid-length texts 6, a long text 4, finding information 2 |
| Listening | 40 | what to do 6, one point 6, overall understanding 3, what do you say 4, quick reply 9 |

Scoring: Language Knowledge = vocabulary + grammar parts; Reading = the four
reading parts; Listening. Each 0–60, pass 19; total 95 of 180.

## How N3 was written

The open N3 list has about 2,100 words not taught earlier. Rare and archaic
entries (酌む, 諮る, 季刊, 足袋…) were left out, and sets of homographs were
taught once with their common spelling (測る for 計る/量る/測る). Every first
meaning was checked against N5 and N4 so that a meaning card never has two
right answers.

Sentences were written without readings and annotated by `tools/furigana.py`,
which also joins numbers and counters into one reading (三階 さんがい, 十分
じゅっぷん). Open JTalk reads word by word, so the build's audio notes
(`tools/cache/audio-notes.txt`, the "respelled" lines) are worth a look: a
reading there that the recording had to change is usually a furigana mistake
(歯 read し, 角 read かく), now fixed.

## How N2 was written

From N2 on, the courses teach practical words only. The open N2 list has
about 1,800 words not taught earlier; old-fashioned, literary and very rare
entries were left out (飢饉, 寒帯, 共産, 兵隊…), along with suffix entries
(～化, ～性) and set greetings already met at lower levels. That leaves 1,235
words a learner will actually read and hear. The kanji are all 370 of the
list, each with lookalikes in `courses/shared/ja/lookalike.txt`.

N2's paper puts vocabulary, grammar and reading in one 105-minute section and
listening in a 50-minute one. Two formats are new:

- **Word formation** (語形成): a prefix, suffix or word part fits the blank
  (非常識, 再提出, 未完成). It is a `file` part like `context`.
- **Integrated understanding**, in reading (two short texts, A and B, on one
  question) and in listening (`integrated`: an explanation of several options,
  then two people choose). The listening type reads `N:` lines as an
  announcer.

N2 has no "what do you say?" (発話表現) listening part.

## How N1 was written

N1 follows the same rule as N2, more strictly: practical only. The open N1 list
has about 2,700 words not taught earlier, many of them literary or rare. Each
was scored by how often it appears in real Japanese text (the `wordfreq`
package), and the common ones were written up by topic: politics, law, the
economy, society, science, health, feelings and the abstract words of
editorials. Common place names and surnames were added so their kanji have
words to go with them. That gives 947 words.

The kanji are the 576 that matter in practice: every untaught jōyō kanji used
by those words, plus every untaught jōyō kanji in the 1,500 most frequent in
newspapers. Rare and name-only kanji were left out. Meanings and readings come
from kanji-data and are listed by frequency, ten to a lesson.

Grammar keeps the 65 patterns you meet in news, business and speeches
(をもって, を余儀なくされる, ならでは, ずにはおかない…) and leaves out the
archaic ones.

The N1 paper has no writing (orthography) or word-formation part: 110 minutes
for language knowledge and reading, 55 for listening, pass 100 of 180.
