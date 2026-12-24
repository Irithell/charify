//! `charify completions`. The scripts read `charify <command> -h` while you type, so flags never go out of date.

use charify::{Code, Error, Result, methods};

const BASH: &str = r#"# bash completion for charify: source <(charify completions bash)
_charify() {
    local cur=${COMP_WORDS[COMP_CWORD]}
    if [[ $COMP_CWORD -eq 1 ]]; then
        COMPREPLY=($(compgen -W "{commands}" -- "$cur"))
    elif [[ ${COMP_WORDS[1]} == completions ]]; then
        COMPREPLY=($(compgen -W "bash zsh fish" -- "$cur"))
    elif [[ ${COMP_WORDS[1]} == font && $COMP_CWORD -eq 2 ]]; then
        COMPREPLY=($(compgen -W "install path remove export" -- "$cur"))
    elif [[ ${COMP_WORDS[1]} == preview && $cur != -* ]]; then
        COMPREPLY=($(compgen -W "{methods}" -- "$cur"))
    elif [[ $cur == -* ]]; then
        COMPREPLY=($(compgen -W "$(charify "${COMP_WORDS[1]}" -h 2>/dev/null | sed -nE 's/^ +(-[a-z], )?(--[a-z-]+).*/\2/p')" -- "$cur"))
    else
        COMPREPLY=($(compgen -f -- "$cur"))
    fi
}
complete -o filenames -o bashdefault -F _charify charify
"#;

const ZSH: &str = r#"#compdef charify
# zsh completion for charify: source <(charify completions zsh), or save as _charify in $fpath
_charify() {
    if (( CURRENT == 2 )); then
        compadd -- {commands}
    elif [[ $words[2] == completions ]]; then
        compadd -- bash zsh fish
    elif [[ $words[2] == font ]] && (( CURRENT == 3 )); then
        compadd -- install path remove export
    elif [[ $words[2] == preview && $PREFIX != -* ]]; then
        compadd -- {methods}
    elif [[ $PREFIX == -* ]]; then
        local -a flags
        flags=(${(f)"$(charify $words[2] -h 2>/dev/null | sed -nE 's/^ +(-[a-z], )?(--[a-z-]+).*/\2/p')"})
        compadd -- $flags
    else
        _files
    fi
}
if [[ $funcstack[1] == _charify ]]; then
    _charify "$@"
else
    compdef _charify charify
fi
"#;

const FISH: &str = r#"# fish completion for charify: charify completions fish | source
function __charify_flags
    set -l cmd (commandline -opc)[2]
    charify $cmd -h 2>/dev/null | string replace -rf -- '^ +(?:-[a-z], )?(--[a-z-]+).*' '$1'
end
complete -c charify -n __fish_use_subcommand -f -a "{commands}"
complete -c charify -n "__fish_seen_subcommand_from completions" -f -a "bash zsh fish"
complete -c charify -n "__fish_seen_subcommand_from font; and not __fish_seen_subcommand_from install path remove export" -f -a "install path remove export"
complete -c charify -n "__fish_seen_subcommand_from preview" -f -a "{methods}"
complete -c charify -n "not __fish_use_subcommand; and string match -q -- '-*' (commandline -ct)" -f -a "(__charify_flags)"
"#;

/// Returns the script for a shell.
pub fn script(shell: Option<&str>, commands: &[&str]) -> Result<String> {
    let script = match shell {
        Some("bash") => BASH,
        Some("zsh") => ZSH,
        Some("fish") => FISH,
        _ => {
            return Err(Error::new(
                Code::InvalidRequest,
                "usage: charify completions bash|zsh|fish",
            ));
        }
    };
    let names: Vec<_> = methods().iter().map(|m| m.name).collect();
    Ok(script
        .replace("{commands}", &commands.join(" "))
        .replace("{methods}", &names.join(" ")))
}
