"""Exercise the Actions fallback even if the checkout or offline tests failed."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import textwrap

workflow = Path(".github/workflows/rgb-pocket-live.yml").read_text()
# Require opt-in before the job can request the protected environment.
job = workflow.split("  live:\n", 1)[1].split("    environment: rgb-pocket-live\n", 1)[0]
condition = " ".join(job.split())
if condition != ("if: >- github.repository == 'pmenglund/rgb' && github.event.repository.private && "
                 "github.ref == 'refs/heads/main' && vars.RGB_POCKET_LIVE_ENABLED == 'true'"):
    raise ValueError("paid live job must require explicit opt-in on private main")
step = workflow.split("        id: evidence\n")[1].split("      - name: Retain selected")[0]
script = textwrap.dedent(step.split("        run: |\n")[1])
for failed in ("CREDENTIAL", "CHECKOUT", "PREPARE", "OFFLINE", "INVESTIGATION", None):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        dest = root / "pocket/run/selected"
        output = root / "output"
        env = dict(PATH=os.environ["PATH"], RGB_POCKET_REVISION="a"*40, RUNNER_TEMP=tmp,
                   GITHUB_OUTPUT=str(output))
        skipped = False
        for stage in ("CREDENTIAL", "CHECKOUT", "PREPARE", "OFFLINE", "INVESTIGATION"):
            env[stage] = "failure" if stage == failed else "skipped" if skipped else "success"
            skipped |= stage == failed
        if not failed:
            dest.mkdir(parents=True)
            (dest / "manifest.json").write_text("{}")
        subprocess.run(["bash", "-e", "-c", script], env=env, check=True)
        selected = Path(output.read_text().strip().removeprefix("directory="))
        manifest = json.loads((selected / "manifest.json").read_bytes())
        if failed:
            if (manifest["stages"][failed.lower()] != "failure" or manifest["retention_days"] != 90
                    or manifest["revision"] != "a"*40 or manifest["result"] != "pending"):
                raise ValueError("lost failure stage or retention")
        elif selected != dest or manifest != {}:
            raise ValueError("replaced the recording")
print("Verified fallback evidence for all five stages and recording selection.")
