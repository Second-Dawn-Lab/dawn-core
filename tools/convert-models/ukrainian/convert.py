"""Download and convert the Ukrainian candidates to CTranslate2 int8 into out/_research/uk (git-ignored).

    python ukrainian/convert.py [candidate ...]     (no argument: all of them)

Set HF_HUB_DISABLE_IMPLICIT_TOKEN=1: the models are public and a stored, expired login would break the download.

The old Helsinki-NLP checkpoints are pickles in the pre-1.6 PyTorch format, which current PyTorch refuses to load
(weights_only). They are read here with an unpickler that allows nothing but tensors and an OrderedDict, and saved as
safetensors, so no code from the file can run.
"""
import pickle, sys, time, types, subprocess
from pathlib import Path
from huggingface_hub import snapshot_download

OUT = Path(__file__).resolve().parent.parent / "out" / "_research" / "uk"
OUT.mkdir(parents=True, exist_ok=True)
CANDIDATES = {
    "base-en-uk": "Helsinki-NLP/opus-mt-en-uk",
    "base-uk-en": "Helsinki-NLP/opus-mt-uk-en",
    "tcbig-en-zle": "Helsinki-NLP/opus-mt-tc-big-en-zle",
    "tcbig-zle-en": "Helsinki-NLP/opus-mt-tc-big-zle-en",
    "bible-sla": "Helsinki-NLP/opus-mt-tc-bible-big-deu_eng_fra_por_spa-sla",
    "bible-sla-en": "Helsinki-NLP/opus-mt-tc-bible-big-sla-en",
    "zle-zle": "Helsinki-NLP/opus-mt-tc-big-zle-zle",
    "base-uk-ru": "Helsinki-NLP/opus-mt-uk-ru",
    "base-ru-uk": "Helsinki-NLP/opus-mt-ru-uk",
}


def restricted_load(path):
    import torch

    allowed = {("collections", "OrderedDict"), ("torch._utils", "_rebuild_tensor_v2"), ("torch._utils", "_rebuild_parameter")}
    storages = {"FloatStorage", "HalfStorage", "LongStorage", "IntStorage", "BoolStorage", "DoubleStorage"}

    class Restricted(pickle.Unpickler):
        def find_class(self, module, name):
            if (module, name) in allowed or (module == "torch" and name in storages):
                return super().find_class(module, name)
            raise pickle.UnpicklingError(f"blocked {module}.{name}")

    mod = types.ModuleType("restricted_pickle"); mod.__dict__.update(dict(Unpickler=Restricted, load=lambda f, **kw: Restricted(f, **kw).load(), dump=pickle.dump, Pickler=pickle.Pickler, UnpicklingError=pickle.UnpicklingError, HIGHEST_PROTOCOL=pickle.HIGHEST_PROTOCOL, DEFAULT_PROTOCOL=pickle.DEFAULT_PROTOCOL))
    return torch.load(path, map_location="cpu", pickle_module=mod, weights_only=False)


def to_safetensors(folder: Path):
    from safetensors.torch import save_file

    if list(folder.glob("*.safetensors")) or not (folder / "pytorch_model.bin").exists():
        return
    state = restricted_load(str(folder / "pytorch_model.bin"))
    save_file({k: v.contiguous().clone() for k, v in state.items()}, str(folder / "model.safetensors"), metadata={"format": "pt"})
    (folder / "pytorch_model.bin").unlink()
    print("  pickle -> safetensors:", len(state), "tensors", flush=True)


only = sys.argv[1:] or list(CANDIDATES)
for name in only:
    repo = CANDIDATES[name]
    dest = OUT / name
    if (dest / "model.bin").exists():
        print(name, "already converted")
        continue
    t = time.time()
    src = snapshot_download(repo, local_dir=str(OUT / "_hf" / name), allow_patterns=["*.json", "*.spm", "*.bin", "*.safetensors", "*.txt", "*.model", "*.vocab", "README.md"], ignore_patterns=["tf_model.h5"])
    print(name, "downloaded", round(time.time() - t), "s", flush=True)
    to_safetensors(Path(src))
    subprocess.run([sys.executable, "-m", "ctranslate2.converters.transformers", "--model", src, "--output_dir", str(dest), "--quantization", "int8", "--copy_files", "source.spm", "target.spm", "--force"], check=True)
    size = (dest / "model.bin").stat().st_size
    print(name, "converted, model.bin", round(size / 1e6), "MB", round(time.time() - t), "s", flush=True)
