"""Compare deployable bytes from the standalone build command and the full CLI."""
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

FITSHC = Path(__file__).resolve().parents[2] / "fitshc"
sys.path.insert(0, str(FITSHC / "scripts"))
from export_build import export


def compile_cli(directory, name, root, *features):
    command = ["cargo", "build", "--locked", "-p", "fitshc", "--bin", "fitshc",
               "--message-format=json-render-diagnostics", *features, *sys.argv[1:]]
    result = subprocess.run(command, cwd=root, stdout=subprocess.PIPE, text=True, check=True)
    for line in result.stdout.splitlines():
        artifact = json.loads(line)
        if artifact.get("executable") and artifact["target"]["name"] == "fitshc":
            src = Path(artifact["executable"])
            return shutil.copy2(src, directory / (name + src.suffix))
    raise RuntimeError("Cargo did not report the fitshc binary")


def compare(directory):
    source = directory / "standalone-src"
    export(source)
    lean = compile_cli(directory, "standalone", source, "--no-default-features",
                       "--features", "build")
    full = compile_cli(directory, "complete", FITSHC)
    policy = ["--address-policy", "35:0:1:5"]
    for kind, filename in (("contract", "App.code"), ("lockscript", "Mini.lockscript")):
        project = directory / kind
        subprocess.run([full, *policy, "init", kind, "--kind", kind], cwd=directory, check=True)
        entry = Path(filename).stem + ".fitsh"
        if kind == "contract":
            subprocess.run([lean, *policy, "fmt", entry], cwd=project, check=True)
            subprocess.run([lean, *policy, "fmt", entry, "--check"], cwd=project, check=True)
        for flavor in ("release", "debug"):
            outputs = []
            for binary in (lean, full):
                target = project / binary.stem
                subprocess.run([binary, *policy, "build", "--" + flavor, "--target", target],
                               cwd=project, check=True)
                artifact = target / flavor / filename
                outputs.append(artifact.read_bytes())
                subprocess.run([lean, *policy, "verify", entry, "--" + flavor, "--code", artifact,
                                "--state", "state.json"], cwd=project, check=True)
                if kind == "contract":
                    subprocess.run([lean, *policy, "show", artifact, "--as", "hex"],
                                   cwd=project, check=True)
            if not outputs[0] or outputs[0] != outputs[1]:
                raise RuntimeError(f"{flavor}/{filename} differs between build modes")
            print(f"Identical {flavor}/{filename} ({len(outputs[0])} bytes)")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="fitsh-build-") as tmp:
        compare(Path(tmp))
