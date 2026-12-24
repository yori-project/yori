# Native fork fixture

This app-owned Rust executable validates explicit native resume/fork argument
forms and acknowledges neutral terminal input. It never calls an agent provider,
reads history or writes daemon metadata. Source UUIDs stay inside its argument
validator; failures print no arguments. Copies named codex and claude remain
native foreground processes after exec.

The copy named bash accepts only interactive startup and the exact login capture
adapter payload. Interactive input selects one of two literal native resumes;
it is not a shell evaluator. Capture execs only the fixed non-login system-shell
payload, with ENV/BASH_ENV removed, and writes its own capture proof. Unknown
invocations refuse. Keep parser tests alongside the argument rules when adding
an explicitly reviewed fixture form.
