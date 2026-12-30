"""Pivot and direct pairs around Ukrainian, with the shipped German and Russian packs (out/*.zip) as the other half.

    python ukrainian/pivot.py
"""
import json, sys
sys.path.insert(0, str(__import__("pathlib").Path(__file__).resolve().parent))
import compare as u

M = lambda name: u.Model(u.unzip(name))
RES = u.RES
de_en, en_de, en_ru, ru_en = M("opus-mt-de-en-ct2-int8"), M("opus-mt-en-de-ct2-int8"), M("opus-mt-en-ru-ct2-int8"), M("opus-mt-ru-en-ct2-int8")
tc_en_uk, bible_en_uk = u.Model(RES / "tcbig-en-zle"), u.Model(RES / "bible-sla")
tc_uk_en, bible_uk_en = u.Model(RES / "tcbig-zle-en"), u.Model(RES / "bible-sla-en")
base_uk_en, base_en_uk = u.Model(RES / "base-uk-en"), u.Model(RES / "base-en-uk")
base_uk_ru, base_ru_uk = u.Model(RES / "base-uk-ru"), u.Model(RES / "base-ru-uk")

UKS = [u.UK[i] for i in u.DE_IDX]
out = {}


def row(label, hyp, ref):
    out[label] = dict(chrf=round(u.score(hyp, ref), 1), out=hyp)
    print(f"{label:62s} chrF {out[label]['chrf']:5.1f}")


print("--- German -> Ukrainian (10 sentences)")
mid = de_en.run(u.DE)[0]
row("de->uk via English: de-en + tc-big en-uk", tc_en_uk.run(mid, ">>ukr<<")[0], UKS)
row("de->uk via English: de-en + bible en-uk", bible_en_uk.run(mid, ">>ukr<<")[0], UKS)
row("de->uk via English: de-en + base en-uk", base_en_uk.run(mid)[0], UKS)
row("de->uk direct: bible (de, en, fr, es, pt -> sla)", bible_en_uk.run(u.DE, ">>ukr<<")[0], UKS)

print("--- Ukrainian -> German")
ukd = [u.UK[i] for i in u.DE_IDX]
for label, m in (("bible sla-en", bible_uk_en), ("tc-big zle-en", tc_uk_en), ("base uk-en", base_uk_en)):
    row(f"uk->de via English: {label} + en-de", en_de.run(m.run(ukd)[0])[0], u.DE)

print("--- Ukrainian -> Russian")
for label, m in (("bible sla-en", bible_uk_en), ("tc-big zle-en", tc_uk_en)):
    row(f"uk->ru via English: {label} + en-ru", en_ru.run(m.run(ukd)[0])[0], u.RU)
row("uk->ru direct: opus-mt-uk-ru (base, 73 MB)", base_uk_ru.run(ukd)[0], u.RU)

print("--- Russian -> Ukrainian")
for label, m in (("tc-big en-uk", tc_en_uk), ("bible en-uk", bible_en_uk)):
    row(f"ru->uk via English: ru-en + {label}", m.run(ru_en.run(u.RU)[0], ">>ukr<<")[0], UKS)
row("ru->uk direct: opus-mt-ru-uk (base, 73 MB)", base_ru_uk.run(u.RU)[0], UKS)

json.dump(out, open(RES / "eval_pivot.json", "w", encoding="utf-8"), ensure_ascii=False, indent=1)
