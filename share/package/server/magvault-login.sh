# At the server's own screen a person who may run it gets Magvault, with nothing to type.
# Leaving it logs out, or opens a command line. Over SSH nothing changes, and when anything
# here fails the shell opens as ever.
case "$-:$(tty):${SSH_CONNECTION:-}" in
*i*:/dev/tty[0-9]*:)
    case " $(id -nG) " in
    *" magvault-admins "* | *" sudo "*)
        /usr/bin/magvault || true
        printf '\nEnter logs out. c and Enter opens a command line: '
        if read -r mv_answer && [ "$mv_answer" != c ]; then
            exit 0
        fi
        unset mv_answer
        ;;
    esac
    ;;
esac
