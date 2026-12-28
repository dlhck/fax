// The notes of `panic_log.blood`: the place where the app stopped, and the name of an Objective-C
// exception. Blood has no hook for a trap, and nothing of Blood can run after one. So these
// functions write a note to a file, and the next start puts it into the log.
//
// A note never has the message of a trap or the reason of an exception: they can hold mail text.
#import "web_mac.h"
#import <objc/objc-exception.h>
#import <fcntl.h>
#import <pthread.h>
#import <signal.h>

static char notes[1024], version[32];
static objc_exception_preprocessor before;
static struct sigaction old_abort;
static __thread char exception_name[64];

// One line: version, time, place, thread, exception, kind. Only functions that a signal handler can
// call, and `snprintf` with plain values.
static void note(const char *place, int size, const char *kind) {
    if (!notes[0]) return;
    char thread[64] = "main", line[512];
    if (!pthread_main_np()) pthread_getname_np(pthread_self(), thread, sizeof thread);
    int n = snprintf(line, sizeof line, "%s\t%ld\t%.*s\t%s\t%s\t%s\n", version, (long)time(NULL), size, place,
                     thread[0] ? thread : "unnamed", exception_name, kind);
    int file = open(notes, O_WRONLY | O_CREAT | O_APPEND, 0600);
    if (file < 0) return;
    write(file, line, (size_t)MIN(n, (int)sizeof line - 1));
    close(file);
}

// Blood writes "blood trap: <kind> in <function> at <file>:<line>" with this function and then ends
// the process. This definition takes the place of the one in the system library.
int dprintf(int fd, const char *format, ...) {
    va_list list, again;
    va_start(list, format);
    va_copy(again, list);
    int result = vdprintf(fd, format, list);
    va_end(list);
    if (strncmp(format, "blood trap: ", 12) == 0) {
        char text[512];
        vsnprintf(text, sizeof text, format, again);
        char *place = strstr(text, " at "), *function = strstr(text, " in ");
        char *from = place ?: function;
        if (from) {
            from += 4;
            // The end is ": index …", " (expr …)" or the end of the line.
            size_t size = strcspn(from, " \t\n");
            if (size && from[size - 1] == ':') size--;
            exception_name[0] = 0;
            note(from, (int)size, "trap");
        }
    }
    va_end(again);
    return result;
}

static id keep_name(id exception) {
    // AppKit also throws and catches exceptions in normal work. Only an abort uses the name.
    exception_name[0] = 0;
    if ([exception isKindOfClass:NSException.class])
        strlcpy(exception_name, [exception name].UTF8String ?: "", sizeof exception_name);
    return before ? before(exception) : exception;
}

static void aborted(int signal) {
    note("unknown", 7, "abort");
    sigaction(SIGABRT, &old_abort, NULL);
    raise(signal);
}

void fax_panic_install(const uint8_t *path, size_t n, const uint8_t *number, size_t m) {
    if (fax_in_capture() || n >= sizeof notes || m >= sizeof version) return;
    memcpy(notes, path, n);
    memcpy(version, number, m);
    before = objc_setExceptionPreprocessor(keep_name);
    struct sigaction action = { .sa_handler = aborted };
    sigaction(SIGABRT, &action, &old_abort);
}
