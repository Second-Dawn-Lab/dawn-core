"""Compares the Ukrainian candidates on 30 made-up sentences per direction (references written by hand): chrF and speed.

    python ukrainian/compare.py        (needs `pip install sacrebleu` next to the converter requirements)

Writes out/_research/uk/eval_direct.json with every translation, for reading."""
import json, sys, time, zipfile
from pathlib import Path
import ctranslate2, sentencepiece as spm
from sacrebleu.metrics import CHRF

HERE = Path(__file__).resolve().parent
RES = HERE.parent / "out" / "_research" / "uk"
OUTZ = HERE.parent / "out"

EN = [
    "Good morning! How did you sleep last night?",
    "I can't find my keys anywhere, and I'm already late for work.",
    "Could you tell me how to get to the nearest train station?",
    "If it rains tomorrow, we will cancel the picnic and stay at home.",
    "My sister lives in Lviv, and she works as a teacher.",
    "The shop closes at eight, so we have to hurry.",
    "Please don't forget to turn off the lights when you leave.",
    "He said he would call me back, but he never did.",
    "We have been waiting for the bus for twenty minutes.",
    "Learning a new language takes patience, practice and curiosity.",
    "Thank you for your email. I will send you the report by Friday.",
    "The invoice has not been paid yet, so please check with the accounting department.",
    "Our quarterly revenue grew by 12 percent compared to last year.",
    "We would like to schedule a call to discuss the contract terms.",
    "The delivery will be delayed by three days because of customs.",
    "Please find the updated presentation attached to this message.",
    "The new software update fixes several security problems and improves battery life by about 15 percent.",
    "I am writing to confirm our appointment on Tuesday at 10:30.",
    "Can everyone see my screen?",
    "Sorry, you were on mute. Could you repeat that, please?",
    "Let's go through the agenda for today.",
    "I think we should postpone the decision until next week.",
    "Who is responsible for the testing phase?",
    "We are running out of time, so let's move on to the next point.",
    "I will share the notes with the whole team after the meeting.",
    "That's a good question. I don't have the exact numbers right now.",
    "i dont know wat u mean, can you explane agian?",
    "Teh meeting starts at nine, pleas dont be late.",
    "We recieved your order and will ship it tommorow.",
    "Thanks for helping me wiht the presentaton yesterday.",
]
EN_CLEAN = EN[:26] + [
    "I don't know what you mean, can you explain again?",
    "The meeting starts at nine, please don't be late.",
    "We received your order and will ship it tomorrow.",
    "Thanks for helping me with the presentation yesterday.",
]
UK = [
    "Доброго ранку! Як ти спав минулої ночі?",
    "Я ніде не можу знайти свої ключі, а я вже запізнююся на роботу.",
    "Чи не могли б ви підказати, як дістатися до найближчого залізничного вокзалу?",
    "Якщо завтра буде дощ, ми скасуємо пікнік і залишимося вдома.",
    "Моя сестра живе у Львові й працює вчителькою.",
    "Магазин зачиняється о восьмій, тому нам треба поспішати.",
    "Будь ласка, не забудь вимкнути світло, коли підеш.",
    "Він сказав, що передзвонить мені, але так і не зробив цього.",
    "Ми чекаємо на автобус уже двадцять хвилин.",
    "Вивчення нової мови потребує терпіння, практики та цікавості.",
    "Дякую за ваш лист. Я надішлю вам звіт до п'ятниці.",
    "Рахунок ще не оплачено, тому, будь ласка, уточніть у бухгалтерії.",
    "Наш квартальний дохід зріс на 12 відсотків порівняно з минулим роком.",
    "Ми хотіли б призначити розмову, щоб обговорити умови договору.",
    "Доставка затримається на три дні через митницю.",
    "Оновлену презентацію додано до цього повідомлення.",
    "Нове оновлення програми виправляє кілька проблем безпеки та покращує час роботи від батареї приблизно на 15 відсотків.",
    "Пишу, щоб підтвердити нашу зустріч у вівторок о 10:30.",
    "Чи всі бачать мій екран?",
    "Вибачте, у вас був вимкнений мікрофон. Чи не могли б ви повторити, будь ласка?",
    "Давайте пройдемося за порядком денним на сьогодні.",
    "Я думаю, що нам варто відкласти рішення до наступного тижня.",
    "Хто відповідає за етап тестування?",
    "У нас закінчується час, тому переходьмо до наступного пункту.",
    "Після зустрічі я поділюся нотатками з усією командою.",
    "Це гарне запитання. Зараз у мене немає точних цифр.",
    "Я не розумію, що ти маєш на увазі, можеш пояснити ще раз?",
    "Зустріч починається о дев'ятій, будь ласка, не запізнюйтеся.",
    "Ми отримали ваше замовлення і відправимо його завтра.",
    "Дякую, що вчора допомогли мені з презентацією.",
]
UK_TYPOS = UK[:26] + [
    "Я не розумію шо ти маєш на увазі можеш пояснити ше раз",
    "Зустріч починаєтся о дев'ятій будь ласка не запізнюйтесь",
    "Ми отримали ваше замовленя і відправимо його зватра",
    "Дякую шо вчора допомогли мені з презентацєю",
]
DE = [
    "Guten Morgen! Wie hast du letzte Nacht geschlafen?",
    "Ich finde meine Schlüssel nirgendwo und bin schon zu spät zur Arbeit.",
    "Könnten Sie mir sagen, wie ich zum nächsten Bahnhof komme?",
    "Wenn es morgen regnet, sagen wir das Picknick ab und bleiben zu Hause.",
    "Das Geschäft schließt um acht Uhr, wir müssen uns also beeilen.",
    "Vergiss bitte nicht, das Licht auszuschalten, wenn du gehst.",
    "Danke für Ihre E-Mail. Ich schicke Ihnen den Bericht bis Freitag.",
    "Die Lieferung verzögert sich wegen des Zolls um drei Tage.",
    "Kann jeder meinen Bildschirm sehen?",
    "Ich denke, wir sollten die Entscheidung auf nächste Woche verschieben.",
]
DE_IDX = [0, 1, 2, 3, 5, 6, 10, 14, 18, 21]
RU = [
    "Доброе утро! Как ты спал прошлой ночью?",
    "Я нигде не могу найти свои ключи, а я уже опаздываю на работу.",
    "Не могли бы вы подсказать, как добраться до ближайшего железнодорожного вокзала?",
    "Если завтра будет дождь, мы отменим пикник и останемся дома.",
    "Магазин закрывается в восемь, поэтому нам надо поторопиться.",
    "Пожалуйста, не забудь выключить свет, когда уйдёшь.",
    "Спасибо за ваше письмо. Я отправлю вам отчёт до пятницы.",
    "Доставка задержится на три дня из-за таможни.",
    "Все видят мой экран?",
    "Я думаю, нам стоит отложить решение до следующей недели.",
]

chrf = CHRF()


class Model:
    def __init__(self, folder, threads=4):
        self.folder = Path(folder)
        self.tr = ctranslate2.Translator(str(folder), device="cpu", compute_type="int8", intra_threads=threads)
        self.src = spm.SentencePieceProcessor(str(self.folder / "source.spm"))
        self.tgt = spm.SentencePieceProcessor(str(self.folder / "target.spm"))

    def run(self, sentences, prefix=None, beam=2):
        out, times = [], []
        for s in sentences:
            toks = self.src.encode(s, out_type=str)
            if prefix:
                toks = [prefix] + toks
            toks = toks + ["</s>"]
            t = time.perf_counter()
            r = self.tr.translate_batch([toks], beam_size=beam, max_decoding_length=256)
            times.append(time.perf_counter() - t)
            out.append(self.tgt.decode(r[0].hypotheses[0]))
        return out, times


def score(hyp, ref):
    return chrf.corpus_score(hyp, [ref]).score


def unzip(name):
    dest = RES / "_prod" / name
    if not (dest / "model.bin").exists():
        dest.mkdir(parents=True, exist_ok=True)
        zipfile.ZipFile(OUTZ / f"{name}.zip").extractall(dest)
    return dest


def main():
    results = {}
    cands_en_uk = {
        "base (opus-mt-en-uk)": ("base-en-uk", None),
        "tc-big (opus-mt-tc-big-en-zle)": ("tcbig-en-zle", ">>ukr<<"),
        "bible-big (-sla)": ("bible-sla", ">>ukr<<"),
    }
    cands_uk_en = {
        "base (opus-mt-uk-en)": ("base-uk-en", None),
        "tc-big (opus-mt-tc-big-zle-en)": ("tcbig-zle-en", None),
        "bible-big (sla-en)": ("bible-sla-en", None),
    }
    report = {}
    for label, (folder, prefix) in cands_en_uk.items():
        if not (RES / folder / "model.bin").exists():
            continue
        m = Model(RES / folder)
        m.run(EN[:2], prefix)  # warm up
        hyp, times = m.run(EN, prefix)
        report[f"en->uk | {label}"] = dict(chrf=round(score(hyp, UK), 1), ms=round(1000 * sum(times) / len(times)), out=hyp, size=round((RES / folder / "model.bin").stat().st_size / 1e6))
    for label, (folder, prefix) in cands_uk_en.items():
        if not (RES / folder / "model.bin").exists():
            continue
        m = Model(RES / folder)
        m.run(UK[:2], prefix)
        for tag, src in (("clean", UK), ("typos", UK_TYPOS)):
            hyp, times = m.run(src, prefix)
            report[f"uk->en {tag} | {label}"] = dict(chrf=round(score(hyp, EN_CLEAN), 1), ms=round(1000 * sum(times) / len(times)), out=hyp, size=round((RES / folder / "model.bin").stat().st_size / 1e6))
    # chrF of the typo part alone (last four sentences) for en->uk
    for k, v in report.items():
        if k.startswith("en->uk"):
            v["chrf_typos"] = round(score(v["out"][26:], UK[26:]), 1)
            v["chrf_rest"] = round(score(v["out"][:26], UK[:26]), 1)
        elif "typos" in k:
            v["chrf_typos"] = round(score(v["out"][26:], EN_CLEAN[26:]), 1)
            v["chrf_rest"] = round(score(v["out"][:26], EN_CLEAN[:26]), 1)
    json.dump(report, open(RES / "eval_direct.json", "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    for k, v in report.items():
        print(f"{k:55s} chrF {v['chrf']:5.1f}  (sentences 1-26 {v.get('chrf_rest','')}, typos {v.get('chrf_typos','')})  {v['ms']:4d} ms/sentence  model.bin {v['size']} MB")


if __name__ == "__main__":
    main()
