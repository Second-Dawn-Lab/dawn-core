# convert-models

Converts [Helsinki-NLP Opus-MT](https://huggingface.co/Helsinki-NLP) models to CTranslate2 int8 and packages them for Second Dawn language packs. See [`docs/models.md`](../../docs/models.md) for the design.

For every language code `X` it builds two models, `en->X` and `X->en`, as `opus-mt-<from>-<to>-ct2-int8.zip` (with `model.bin`, the SentencePiece files and a `manifest.json`).

## Setup

Needs Python 3.10+. The first install downloads PyTorch (CPU is enough).

```bash
cd tools/convert-models
py -3.12 -m venv .venv
.venv/Scripts/python -m pip install -r requirements.txt --extra-index-url https://download.pytorch.org/whl/cpu
```

## Run

```bash
# Which directions exist on Hugging Face? (no downloads)
.venv/Scripts/python convert.py de ur fr es it tr ar ru zh ja --check-only

# Convert German and Urdu, and merge the entries into the catalog
.venv/Scripts/python convert.py de ur --update-catalog ../../models/catalog.json
```

- Output goes to `out/` (git-ignored): the zips, `catalog.entries.<languages>.json` for pasting, and a Hugging Face download cache in `out/_hf/`.
- The converter writes `urls` as a `file://` url to the zip in `out/`, so you can test the whole download flow locally. Before publishing, upload the zips (see "Hosting the packs" in [docs/models.md](../../docs/models.md)) and replace the urls with the commit-pinned Hugging Face urls.
- `make_model_card.py` writes the model card (`out/README.md`) for the Hugging Face repo from `models/catalog.json`.
- A direction that does not exist on Hugging Face is reported and the language is skipped. Nothing is substituted.
- Multi-target models (such as `en->zh`) need a language token; the script records it as `prefix` if the model's vocabulary contains one of its preferred tokens, and warns otherwise.
- Existing zips are reused; delete one to convert it again.

## Ukrainian (not made with `convert.py`)

`convert.py uk` would give the small Opus-MT pair, which is not what ships (see `docs/ukrainian.md`). The shipped packs are the bigger models, built with
`ukrainian/convert.py` (download, convert) and `package_multi.py` (zip, catalog entry):

```bash
# Windows PowerShell: $env:HF_HUB_DISABLE_IMPLICIT_TOKEN = "1"   (public models need no login; an expired stored login breaks the download)
.venv/Scripts/python ukrainian/convert.py tcbig-en-zle tcbig-zle-en bible-sla bible-sla-en base-en-uk base-uk-en
.venv/Scripts/python package_multi.py --dir out/_research/uk/tcbig-en-zle --id opus-mt-tc-big-en-zle-ct2-int8 \
    --source-repo Helsinki-NLP/opus-mt-tc-big-en-zle --license CC-BY-4.0 --sources en --targets uk --prefix ">>ukr<<" \
    --language "uk:Ukrainian:Українська" --catalog ../../models/catalog.json
.venv/Scripts/python package_multi.py --dir out/_research/uk/bible-sla-en --id opus-mt-tc-bible-big-sla-en-ct2-int8 \
    --source-repo Helsinki-NLP/opus-mt-tc-bible-big-sla-en --license Apache-2.0 --sources uk --targets en \
    --language "uk:Ukrainian:Українська" --catalog ../../models/catalog.json
.venv/Scripts/python ukrainian/compare.py      # 30 sentences per direction, chrF, speed
.venv/Scripts/python ukrainian/pivot.py        # German/Russian pivots and the direct pairs
```

The old Helsinki checkpoints are pickles in a format current PyTorch refuses to load; `ukrainian/convert.py` reads them with an unpickler that
allows only tensors and an `OrderedDict`, and saves safetensors first, so no code from the file can run.

`package_multi.py` writes `file://` urls so the packs can be tested locally. The catalog entries of packs that are not uploaded yet carry the
**placeholder commit** (forty zeros) in their Hugging Face urls; after the upload, `set_pack_commit.py <commit> --repo owll-language-packs` (and
`--repo owll-dictionaries` for the dictionary) replaces it. Never release with a placeholder left.

Model files must never be committed.
