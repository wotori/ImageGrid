"""Run S3 binaries with network denied on macOS, including all child processes."""
from pathlib import Path
import json
import os
import subprocess
import sys

root = Path(__file__).resolve().parents[3]
if sys.platform != "darwin":
    sys.exit("Requires sandbox-exec. Use the job tests in an isolated offline runner on other hosts.")
cases = json.loads((root / "tests/scenarios/S3.json").read_text())
assert len(cases["independentCases"]) == 8
groups = {
    "imagegrid-jobs": ["consent", "budget", "dispatch", "recovery", "reopens", "egress"],
    "imagegrid-providers": ["higgsfield_contract"],
}
for package, tests in groups.items():
    command = ["cargo", "test", "--offline", "--locked", "--no-run", "--message-format=json", "-p", package]
    for name in tests:
        command.extend(["--test", name])
    output = subprocess.check_output(command, cwd=root, text=True)
    found = set()
    for line in output.splitlines():
        artifact = json.loads(line)
        if artifact.get("executable") and artifact["target"]["name"] in tests:
            found.add(artifact["target"]["name"])
            env = dict(os.environ, HIGGSFIELD_API_KEY="s3-token", HIGGSFIELD_RESULT_URL="https://invalid.test/?sig=s3-signed-url")
            run = subprocess.run(["/usr/bin/sandbox-exec", "-p", "(version 1)(allow default)(deny network*)", artifact["executable"]],
                                 cwd=root, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
            if "s3-token" in run.stdout or "s3-signed-url" in run.stdout:
                sys.exit("Sensitive marker in test output")
            print(run.stdout, flush=True)
            run.check_returncode()
    assert found == set(tests)
