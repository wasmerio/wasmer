//#ExpectedStdout: posix_spawn open onto occupied fd test passed

// posix_spawn used to fail with EEXIST when an "open" file action targeted a
// descriptor that was already open. It must replace that descriptor instead:
//
//   parent: fd 10 reads "parent"
//   child:  fd 10 reads "child", because of the file action

#include <assert.h>
#include <fcntl.h>
#include <spawn.h>
#include <stdio.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

#define TARGET_FD 10

static const char* parent_file = "posix_spawn_open_parent";
static const char* child_file = "posix_spawn_open_child";

static void write_file(const char* path, const char* text) {
  int fd = open(path, O_CREAT | O_TRUNC | O_WRONLY, 0644);
  assert(fd >= 0);
  assert(write(fd, text, strlen(text)) == (ssize_t)strlen(text));
  assert(close(fd) == 0);
}

static void assert_target_fd_reads(const char* expected) {
  char text[16] = {0};
  assert(pread(TARGET_FD, text, sizeof(text) - 1, 0) > 0);
  assert(strcmp(text, expected) == 0);
}

// Runs this program again as a child, with child_file opened on TARGET_FD.
static void run_child(void) {
  posix_spawn_file_actions_t actions;
  assert(posix_spawn_file_actions_init(&actions) == 0);
  assert(posix_spawn_file_actions_addopen(&actions, TARGET_FD, child_file,
                                          O_RDONLY, 0) == 0);

  char* child_argv[] = {"main", "child", NULL};
  pid_t pid = 0;
  int err = posix_spawn(&pid, "./main", &actions, NULL, child_argv, NULL);
  if (err != 0) {
    fprintf(stderr, "posix_spawn: %d (%s)\n", err, strerror(err));
  }
  assert(err == 0);
  assert(posix_spawn_file_actions_destroy(&actions) == 0);

  int status = 0;
  assert(waitpid(pid, &status, 0) == pid);
  assert(WIFEXITED(status) && WEXITSTATUS(status) == 0);
}

int main(int argc, char** argv) {
  if (argc > 1) {
    // We are the child.
    assert_target_fd_reads("child");
    return 0;
  }

  write_file(parent_file, "parent");
  write_file(child_file, "child");

  // Occupy TARGET_FD, so the file action has something to replace.
  int fd = open(parent_file, O_RDONLY);
  assert(fd >= 0);
  assert(dup2(fd, TARGET_FD) == TARGET_FD);
  assert_target_fd_reads("parent");

  run_child();

  // The file action must not change the parent's descriptor.
  assert_target_fd_reads("parent");

  printf("posix_spawn open onto occupied fd test passed\n");
  return 0;
}
