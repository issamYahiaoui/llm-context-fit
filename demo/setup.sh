# Sourced (hidden) at the start of demo/walkthrough.tape.
export PS1='$ '
# Prints a highlighted caption and erases the command line that called it.
caption() { printf '\033[1A\033[2K\r\033[1;30;43m  %s  \033[0m\n\n' "$*"; }
mkdir -p examples/node_modules
ln -sfn ../../bindings/node examples/node_modules/llm-context-fit
