# Korean: the six chapters

Korean has one standard exam, the TOPIK, with six levels like the JLPT. It
comes in two papers: TOPIK I (levels 1–2) has listening and reading only, all
multiple choice, out of 200 points (level 1 from 80, level 2 from 140).
TOPIK II (levels 3–6) adds a written section, out of 300 points (level 3 from
120, 4 from 150, 5 from 190, 6 from 230). There is also an internet-based
TOPIK with different question counts and scores; the mock exams copy the
paper test, the one most people sit.

| Chapter | Course id  | Level        | Mock exam                          |
|---------|------------|--------------|------------------------------------|
| 1       | ko-topik1  | TOPIK 1      | TOPIK I, pass at 80 / 200          |
| 2       | ko-topik2  | TOPIK 2      | TOPIK I, pass at 140 / 200         |
| 3       | ko-topik3  | TOPIK 3      | TOPIK II without writing           |
| 4       | ko-topik4  | TOPIK 4      | TOPIK II without writing           |
| 5       | ko-topik5  | TOPIK 5      | TOPIK II without writing           |
| 6       | ko-topik6  | TOPIK 6      | TOPIK II without writing           |

Each chapter `requires` the one before, so they share one review queue.
TOPIK I's paper: listening 40 minutes, 30 questions; reading 60 minutes,
40 questions. TOPIK II's: listening 60 minutes, 50 questions; writing 50
minutes, 4 questions (left out, as the app can't mark it); reading 70 minutes,
50 questions.

## What's different from Japanese and Spanish

- **Hangul first.** Chapter 1 opens with ten Hangul lessons: vowels, the three
  kinds of consonant (plain, aspirated, tense), combined vowels and final
  consonants. Like kana, each block gets a card: see it, type its sound in
  Revised Romanization (가 → ga). It's quicker to learn than kana: about 40
  letters that build into blocks.
- **Typing Korean.** Cards that ask for the word in Korean take Hangul. On an
  ordinary keyboard the app reads the keys as the standard Korean layout
  (두벌식): `dkssud` becomes 안녕, the way a Korean keyboard would. A real
  Korean input method (fcitx5-hangul) works too. A layout guide folds out
  under the box. Spacing differences are accepted with a reminder.
- **Pronunciation in brackets.** Korean is often said differently from how it's
  spelled (국물 is said 궁물). Where it is, a word shows its pronunciation in
  brackets, as Korean dictionaries do: 국물 [궁물]. These come from g2pkk and
  are kept in each course's `pronunciation-cache.json`.
- **Politeness.** The default speech level is the polite 해요 style (먹어요).
  The formal 합니다 style comes in early for announcements and the exam; the
  casual 반말 style in chapter 2.
- **Numbers.** Two sets, native (하나, 둘) and Sino-Korean (일, 이), each with
  the counters that use it. Example sentences write numbers in Hangul, so the
  audio says what the text says.

## The voice

Kokoro has no Korean, so Korean uses MeloTTS (MIT licence), which has one
voice, a woman's. Every speaker in a listening script is read by her; the
scripts name speakers in the transcript (남자, 여자) as the TOPIK does.

MeloTTS runs in its own Python, set up by `tools/korean-voice-samples.sh` in
`~/.cache/manabi-melo` (its libraries are older than the build's). To record a
Korean course, use that Python:

    ~/.cache/manabi-melo/.venv/bin/python tools/build.py ko-topik1 audio

`tools/melo_server.py` is the bridge the builder talks to. `MELO_PYTHON`
overrides where it looks.

## The mock exam

Chapter 1's mock is a full TOPIK I paper: listening (40 minutes, 30
questions) then reading (60 minutes, 40 questions), each scored out of 100.

- Listening: six answers and replies (the TOPIK's first questions), eighteen
  short conversations (where are they, what about, what matches, the woman's
  main point) and six longer conversations and announcements. Questions are
  read and printed in Korean, as in the real paper.
- Reading: what is it about (3), fill the blank (6, from the grammar lessons),
  what is NOT true about a notice (3), what matches a short text (3), the main
  idea (3) and eleven longer texts with two questions each (22).

The TOPIK has no minimum per paper, so the mock has none either: 80 of 200
passes (level 1). The exam.txt and listening.txt pools hold two papers' worth
of questions.

## Chapter outlines

**1 · TOPIK 1.** Hangul; greetings, introductions, family, numbers (both
sets), time and dates, food and ordering, shopping, places and directions,
the day, weather. Grammar: 이에요/예요, 은/는, 이/가, 을/를, 에/에서, the
polite present 아요/어요, 안 and 못, past 았/었, future ~(으)ㄹ 거예요,
~고 싶다, ~(으)세요, ~고, 하고/와/과, 도, 만, counters, 있다/없다.

**2 · TOPIK 2.** Written: 624 words in 15 units (travel, health, work,
study, feelings and character, money and shopping, home, keeping in touch,
free time and culture, nature and weather, cooking, people and events, time,
everyday verbs, describing things), 39 grammar lessons, 12 reading texts and
72 listening items. Grammar: ~아/어야 하다, ~(으)니까, ~(으)면, ~는데,
~(으)려고, ~아/어 보다, the three modifiers (~는, ~(으)ㄴ, ~(으)ㄹ), 반말,
~기 전에, ~(으)ㄴ 후에, ~(으)ㄹ 때, ~겠-, ~지요, ~네요, ~(으)ㄹ게요,
~아/어도 되다, ~(으)면 안 되다, ~지 마세요, ~지 않다, ~(으)ㄴ 적이 있다,
~기 때문에, ~것 같다, ~는 것/~기, ~게, ~아/어지다, ~게 되다, ~(으)면서,
~거나, 보다/처럼, 마다/밖에, ~아/어 있다, ~기로 하다, ~(으)려면,
~(으)ㄹ래요, ~(으)ㄴ 지, ~는 동안. (~(으)ㄹ 수 있다, ~아/어서, ~지만,
~고 있다, 합니다 and honorifics came in chapter 1.)

How it was written: words a TOPIK 2 candidate meets in daily life, none
repeated from chapter 1 (homonyms such as 이 "tooth" get their own id).
Example sentences stay in the 해요 style and use only the grammar of
chapters 1 and 2; indirect speech (~대요, ~다고 하다) waits for chapter 3.
Every drill was checked so that no wrong option also makes a correct
sentence. Pronunciations in `pronunciation-cache.json` come from g2pkk, the
same tool MeloTTS uses, with two phrases fixed by hand where g2pkk joined
sounds across a space (길을 잃다, 약속을 어기다).

**3 · TOPIK 3.** Written: 717 words in 20 units (society and news, work
and the economy, education, health, the environment, media, people and
communication, technology, forms and public services, transport, housing,
feelings, abstract words, everyday verbs, adjectives and adverbs, linking
words, leisure, shopping and food, daily life, careers, measuring),
40 grammar lessons, 8 reading texts and 116 listening items. Grammar:
reported speech (~다고/냐고/자고/(으)라고 하다 and the short ~대요 forms),
~는데도, ~아/어도, ~거든요, ~잖아요, ~던, ~더라고요, ~(으)ㄹ수록,
~는 바람에, ~덕분에, ~(으)ㄹ 뻔하다, ~는 편이다, ~는 대로, ~자마자, ~다가,
~았/었다가, ~는 길에, ~(으)ㄹ 테니까, ~(으)ㄹ까 봐, ~도록, ~게 하다,
passive and causative verbs, ~아/어 놓다/두다, ~아/어 버리다, ~나 보다,
~(으)ㄹ지도 모르다, ~는지, ~기 위해서, ~는 대신에, ~(으)ㄹ 만하다,
~(으)ㄹ걸 그랬다, ~아/어 보이다, ~다 보면, ~에 따르면, ~(ㄴ/는)다면.
News items in examples and texts use the written 한다 style.

The mock is the first TOPIK II paper without writing: listening 60 minutes,
50 questions (next line 5, what they'll do 4, conversations and
announcements 25, the speaker's point 16); reading 70 minutes, 50 questions
(grammar blanks 2, similar meaning 2, what an advert is about 4, notices and
short texts 4, sentence order 3, headlines 3, the missing part 2, and
fifteen longer texts with two questions each). Level 3 is 120 of 300 with
writing; the mock scales that to 80 of 200. Pronunciations for phrases with
spaces are worked out word by word, so g2pkk doesn't join sounds across the
space.

**4 · TOPIK 4.** Written: 615 words in 21 units (society today and
public debate, working life, money and the economy, health and medicine,
the environment, education, character, news and media, the arts, science
and the digital world, verbs for discussing and making things happen,
-적 words and evaluative adjectives, adverbs and links, body-part idioms,
proverbs, community, life events, consumers, travel, and the words reports
are written in), 40 grammar lessons, 8 reading texts and 116 listening
items. Grammar: the plain written style (한다), ~느라고, ~더니,
~았/었더니, ~던데요, ~기를 바라다, ~(으)ㄹ 뿐만 아니라, ~(으)ㄹ 뿐이다,
~(으)ㄴ 채로, ~(으)ㄹ 정도로, ~는 반면에, ~만큼, ~기 마련이다, ~탓에,
~기는커녕, ~는 데다가, ~는 사이에, ~고 보니, ~다 보니, ~(으)ㄹ 줄
알다, ~는 줄 알았다, ~(으)ㄹ 리가 없다, ~(으)ㄹ까 하다, ~기로 되어
있다, ~도록 하다, ~아/어야겠다, ~기만 하면, ~더라도, ~아/어서 그런지,
~에 대해, ~을/를 통해, ~에 따라, ~(으)로 인해, ~듯이, ~아/어 오다/가다,
~고 말다, ~는 한, ~다니요, ~(으)ㄹ 텐데, ~는 셈이다. The mock has the
same shape as chapter 3's; level 4 is 150 of 300, scaled to 100 of 200.

**5 · TOPIK 5.** About 500 words for public life, the economy, society,
science, psychology, language, history and law, with common four-character
expressions (사자성어) and idioms, and the vocabulary of written Korean.
Grammar: ~는 바와 같이, ~는 한편, ~기에, ~길래, ~건만, ~는 둥 마는 둥,
~는 마당에, ~(으)ㄹ 바에야, ~기 십상이다, ~는 법이다, ~기 나름이다,
~(으)ㄹ세라, ~(으)ㄴ들, ~거니와, ~고서야, ~다손 치더라도, ~기 짝이 없다,
~(으)ㄹ 따름이다, ~(으)로서/(으)로써, ~에 불과하다, ~에 달려 있다,
~을/를 비롯해, ~을/를 막론하고, ~는 가운데, ~(으)ㅁ, ~(으)ㄴ 나머지,
~는 김에, ~는 통에, ~(으)ㄹ 지경이다, ~았/었더라면, ~거든, ~(으)ㄹ지라도,
~고자, ~는 데 반해, ~(으)므로, ~(으)며, ~자, ~(ㄴ/는)다는, ~는 이상,
~(으)ㄹ까 말까. Reading is editorials, science articles, reviews and
essays; listening adds lectures, documentaries, interviews and debates.
Level 5 is 190 of 300, scaled to 127 of 200.

**6 · TOPIK 6.** About 500 words for diplomacy and politics, finance,
health and care, technology and the media, academic Korean, crime, courts
and disasters, and working life, with formal report verbs, common proverbs
and more four-character expressions. Grammar: ~(으)ㄹ뿐더러, ~는 한이
있더라도, ~(으)ㄹ망정, ~기에 망정이지, ~는 척하다, ~기 일쑤이다, ~(으)ㄹ
법하다, ~(으)ㄴ 셈 치다, ~(으)ㄹ 겸, ~아/어 봤자, ~(으)나 마나, ~다시피,
~(으)ㄹ 게 뻔하다, ~(으)ㄹ 나위 없다, ~기가 무섭게, ~에도 불구하고,
~에 의해, ~을/를 바탕으로, ~을/를 계기로, ~에 앞서, ~에 그치다, ~(으)ㄹ
우려가 있다, ~는 추세이다, ~는 데 있어서, ~는 것으로 나타나다, ~고 해서,
~(으)ㄹ 게 아니라, ~기보다는, ~아/어 대다, ~아/어 내다, ~(으)ㄹ락 말락,
~답다, ~다 못해, ~느니, ~는 등, ~에 비해, ~는 터라, ~아/어 가지고,
~(으)ㄹ 수밖에 없다, ~지 그래요. Reading is policy editorials, research
articles, reviews and essays; listening adds academic lectures, panel
debates and interviews. Level 6 is 230 of 300, scaled to 153 of 200.
