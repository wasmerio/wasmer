//#ExpectedStdout: posix_spawn open onto occupied fd test passed
#include <assert.h>
#include <fcntl.h>
#include <spawn.h>
#include <stdio.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

#define TARGET_FD 10

static const char* original_path = "posix_spawn_open_original";
static const char* replacement_path = "posix_spawn_open_replacement";

static void write_file(const char* path, char value) {
  int fd = open(path, O_CREAT | O_TRUNC | O_WRONLY, 0644);
  assert(fd >= 0);
  assert(write(fd, &value, 1) == 1);
  assert(close(fd) == 0);
}

static char read_target_fd(void) {
  char value = 0;
  assert(pread(TARGET_FD, &value, 1, 0) == 1);
  return value;
}

int main(int argc, char** argv) {
  if (argc >= 2 && strcmp(argv[1], "child") == 0) {
    assert(read_target_fd() == 'R');
    return 0;
  }

  write_file(original_path, 'O');
  write_file(replacement_path, 'R');

  int fd = open(original_path, O_RDONLY);
  assert(fd >= 0);
  if (fd != TARGET_FD) {
    assert(dup2(fd, TARGET_FD) == TARGET_FD);
    assert(close(fd) == 0);
  }

  posix_spawn_file_actions_t actions;
  assert(posix_spawn_file_actions_init(&actions) == 0);
  assert(posix_spawn_file_actions_addopen(&actions, TARGET_FD, replacement_path,
                                          O_RDONLY, 0) == 0);

  char* child_argv[] = {"main", "child", NULL};
  pid_t pid = 0;
  int err = posix_spawn(&pid, "./main", &actions, NULL, child_argv, NULL);
  if (err != 0) {
    fprintf(stderr, "posix_spawn: %d (%s)\n", err, strerror(err));
    return 1;
  }
  assert(posix_spawn_file_actions_destroy(&actions) == 0);

  int status = 0;
  assert(waitpid(pid, &status, 0) == pid);
  assert(WIFEXITED(status));
  assert(WEXITSTATUS(status) == 0);

  // The file action only applies to the child.
  assert(read_target_fd() == 'O');

  printf("posix_spawn open onto occupied fd test passed\n");
  return 0;
}
