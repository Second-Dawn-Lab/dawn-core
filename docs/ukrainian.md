# Ukrainian (`uk`)

Added in December 2026 after a request on GitHub (owll issue 9). This page is the record of the model choice and of what was checked.
Everything here was measured on one machine (Intel Core i5-9500T, 6 cores, no GPU; CTranslate2 int8, beam 2, 4 threads).

## What ships

| | |
|---|---|
| Translation, English to Ukrainian | `Helsinki-NLP/opus-mt-tc-big-en-zle` (CC-BY-4.0), pack `opus-mt-tc-big-en-zle-ct2-int8.zip`, 220.7 MB, target token `>>ukr<<` |
| Translation, Ukrainian to English | `Helsinki-NLP/opus-mt-tc-bible-big-sla-en` (Apache-2.0), pack `opus-mt-tc-bible-big-sla-en-ct2-int8.zip`, 221.7 MB |
| Dictionary | Wiktionary through kaikki.org (CC BY-SA 4.0): `en-uk.zip`, 5.9 MB, 31,541 Ukrainian and 33,384 English headwords |
| Pivot | German, French, ... to and from Ukrainian go through English; Russian too |
| Quality mode | polish: Hy-MT2 (default) and Index-Translate; **not** Phi-4 mini; no tone picker for Ukrainian |
| Text recognition | Windows OCR language `uk-UA` (installed by the user in Windows) |
| Detection, sentence splitter | Ukrainian vs Russian word lists, Ukrainian abbreviations and quotes |

The catalog is **compiled into the app** (`Catalog::bundled`, `include_str!` in `dawn-models`); nothing is fetched at runtime. Ukrainian therefore appears
only in an Owl-L release built with the new `models/catalog.json`; uploading the packs alone does nothing for existing installations.

## The translation models

All candidates were converted to CTranslate2 int8 with the same pipeline. 30 made-up English sentences (everyday, business, meeting style, and four with typos)
with hand-written Ukrainian references, and the Ukrainian sentences back to English. chrF is computed against my own references (I am not a native
speaker), so read it as a ranking, not as an absolute quality number; every output was also read.

| Direction | Candidate | Licence | model.bin | Time per sentence | chrF | with typos in the source |
|---|---|---|---|---|---|---|
| en → uk | `opus-mt-en-uk` (Marian base) | Apache-2.0 | 78 MB | 72 ms | 60.6 | 44.5 |
| en → uk | **`opus-mt-tc-big-en-zle`** (transformer-big) | CC-BY-4.0 | 243 MB | 150 ms | **69.4** | 59.4 |
| en → uk | `opus-mt-tc-bible-big-deu_eng_fra_por_spa-sla` | Apache-2.0 | 244 MB | 152 ms | 67.8 | 60.3 |
| uk → en | `opus-mt-uk-en` (Marian base) | Apache-2.0 | 78 MB | 56 ms | 73.8 | 72.2 |
| uk → en | `opus-mt-tc-big-zle-en` | CC-BY-4.0 | 242 MB | 126 ms | 80.7 | 69.2 |
| uk → en | **`opus-mt-tc-bible-big-sla-en`** | Apache-2.0 | 244 MB | 119 ms | **82.7** | 74.8 |

(The typo columns are the last four sentences: three English sentences with typos translated to Ukrainian, and Ukrainian typos translated to English.)

Why these two:

* **The small English to Ukrainian model answers in Russian.** In 4 of 30 sentences it produced Russian or a Russian mix ("Он сказал, что перезвонит мне ...", "Мы хотели бы запланировать звонок, чтобы ...", "Я пишу, чтобы подтвердить нашу прием вторник ...", "Мы передали ваше замовлення и отправим его в томороу"); the big models never did. It scored about 9 points below them. Together with weaker word choice ("благання не запізнюються") that rules it out, even though it is a third of the size.
* **English to Ukrainian: the transformer-big `tc-big-en-zle`** scored highest, wrote Ukrainian in every sentence and handles register naturally; the bible model is
  close (67.8) and copes slightly better with typos (a typo neither can read stays in Latin letters: "Agian", "tomorrow"), so the choice is narrow. The deciding extra: the app already shows "English
  source clean-up" before translation, which removes most of the typo difference.
* **Ukrainian to English: the bible-big `sla-en`** is best (82.7, also on the sentences with typos), and it is Apache-2.0.
* **Rejected:** `opus-mt-synthetic-en-uk` (trained on GPT-4o output; the terms for such data are unclear and its own card reports chrF 51.7 on FLORES+), the older `opus-mt-en-zle`
  and `opus-mt-zle-en` (small, same family as the weak base models), and the multilingual `mul-mul` models (about 1 GB, no gain).
* All licences were read on the model cards: three are Apache-2.0, `tc-big` models are CC-BY-4.0. The catalog and the About page credit "Helsinki-NLP / OPUS-MT" as for the other packs.

**Size.** 442 MB for Ukrainian (two packs) against about 130 MB for a language like German. The small pair would be 155 MB but is not good enough. Only the 442 MB
are the problem: the same size as Urdu/Hindi/Punjabi/Bengali together (445 MB). If that is too much, the honest alternative is the small uk → en model (it is acceptable,
73.8) with the big en → uk model.

## Pivot and direct pairs

German is the other half in these 10-sentence checks (`ukrainian/pivot.py`); Ukrainian to Russian and back use the shipped Russian pack.

| Pair | Route | chrF |
|---|---|---|
| de → uk | de-en + `tc-big` en-uk (**what Owl-L does**) | 67.3 |
| de → uk | de-en + bible en-uk | 65.4 |
| de → uk | direct with the bible model (it reads German) | 63.2 |
| uk → de | bible `sla-en` + en-de (**what Owl-L does**) | 72.5 |
| uk → de | `tc-big` zle-en + en-de | 74.2 |
| uk → ru | via English (bible `sla-en` + en-ru) | 67.4 |
| uk → ru | direct small `opus-mt-uk-ru` (73 MB) | 79.8 |
| ru → uk | via English (ru-en + `tc-big` en-uk) | 72.9 |
| ru → uk | direct small `opus-mt-ru-uk` (73 MB) | 81.9 |

German to Ukrainian through English works (67), and the direct bible model is *worse* than the pivot, so it is not used for German. Between Ukrainian and Russian the
direct small models are far better (+10 points). They are **not** in the catalog: two more downloads of 73 MB for people who need exactly that pair. They would be a
cheap follow-up (two more models in the catalog, listed by `uk` and served only to `ru` and `uk`).

## Quality mode (polish, tone, Write)

Run through the app's own code (`tasks::polish`, which retranslates with `prompts::translate_intended`, and `tasks::write`) with the three built-in models,
`temperature 0`: 12 English sentences polished into Ukrainian, 10 Ukrainian sentences polished into English, formal and informal address for 3 sentences and
6 Write tab tasks on Ukrainian text. (A first round used a prompt the app does not send; these are the corrected results.)

| Model | Polish into Ukrainian | Polish into English | Tone (Ви / ти) | Write tab |
|---|---|---|---|---|
| **Hy-MT2 1.8B** (lists Ukrainian among its 33 languages) | mostly natural, never Russian; two clear errors in 12 ("ви були на мові" for "on mute"; a second one came from a prompt layout that is no longer used for English sources) | good | **informal (ти) does not work**: ignored once, rejected by the tone check once, nothing to change once; formal is what it writes anyway | fixed 3 of 3 grammar mistakes, formal and shorter ok, casual clumsy |
| **Index-Translate 2B** | careful, small changes | good | informal applied to 1 of 3 ("Можеш сказати, де ти живеш?"), one broken sentence, one left formal | fixed 1 of 3, others unchanged |
| **Phi-4 mini** | changed little, and several changes add errors ("деякі місця", "мене звяжеться", "Добрий ранковий час") | left every draft unchanged | ignored | fixed 1 of 3, casual wrong ("Привіт, пане Коваленку, дайте знати ...") |

Decision: Ukrainian is polished by Hy-MT2 and Index-Translate, and **Phi-4 mini is not used for it** (`languages` in the catalog), so the Write tab takes a translation
model, as for Arabic, Turkish, Urdu and Hindi; with only Phi-4 mini installed, polishing Ukrainian is skipped with the usual note.

**No tone picker for Ukrainian.** Neither form is reliable. Informal address is answered with "Ви". Formal, tried on 22 casual sentences, often left "ти" as it was (both models), and Hy-MT2 turned "I miss you so much" into
"you miss me very much" and wrote a stray "Ви," in front of sentences. So Ukrainian is left out of `tone_available` (and of `TONE_LANGUAGES` in Owl-L). Ukrainian as the
*source* still counts: a Ukrainian text that addresses someone can take a tone in German, Russian and so on (`tone_check`). Offer it again when a model writes ти reliably.

The answer check (`validate.rs`) rejects a Ukrainian answer with the Russian-only letters ы, э, ъ, ё, and a Russian answer with Ukrainian-only letters.

## Dictionary

Built with `dawn-dict-build pair uk Ukrainian` from the kaikki.org extracts of 2026-10: 31,541 entries Ukrainian to English, 33,384 English to Ukrainian (the same size as Turkish, "fair"),
5.9 MB. Inflected forms lead to the base form (книгами leads to книга); stress marks are ignored when looking up. Found and fixed during the checks: text uses the typographic apostrophe (п’ятниця), the pack
spells the plain one, so a lookup that finds nothing is repeated with the apostrophes straightened (`dawn-dict`, for every language).

## Text recognition (OCR)

Windows OCR uses the installed OCR language; Owl-L maps the code `uk` to a tag starting with `uk` (`uk-UA`), and a missing language gives the usual "Windows cannot read Ukrainian yet. Install its text recognition
(OCR) language in Windows." with the button to open Windows' language settings. **Not verified here:** this development PC has only de-DE and en-GB OCR installed, and listing the optional features needs administrator
rights, so I could not confirm that Windows offers Ukrainian text recognition (as far as I know it does, as the optional feature `Language.OCR~~~uk-UA`). Russian recognition is never used instead (it misreads і, ї, є, ґ).

## Detection and sentences

* `whatlang` already knew Ukrainian (it was in the language list). Short Cyrillic text is the weak spot, so Ukrainian and Russian got function words (і, та, що, це, він ... against и, что, это, он ...) and
  common short words (привіт, дякую, ласка against привет, спасибо, пожалуйста).
* The sentence splitter has Ukrainian rules: abbreviations (вул., просп., тел., проф., напр. ...), initials (І. Франко, "т. д."), and the closing quote “ of „...“ next to « ».

## Tests

* Unit: `dawn-translate` (detection, splitter), `dawn-models` (`ukrainian_is_a_full_language`), `dawn-llm` (pronouns, no tone, answer language), `dawn-ocr` (tag), `dawn-dict` (apostrophe).
* Real models (ignored): `cargo test -p dawn-translate --test ukrainian -- --ignored --nocapture` (both directions, German and Ukrainian both ways through English, no Russian output),
  `DAWN_DICT_DIR=... cargo test -p dawn-dict --test real_pack -- --ignored` (Ukrainian lookups).

## Known: meaning drift through English

Ukrainian to German goes through English, and a meaning can shift on the way: «чи вам зручно» ("whether it suits you") came out as "ob es Ihnen gut geht" ("whether you are doing well"). Not fixed (noted December 2026); the meaning check of Quality mode compares with the fast translation, so it does not catch an error the fast translation made itself.
