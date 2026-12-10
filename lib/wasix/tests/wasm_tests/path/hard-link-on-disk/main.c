//#ExpectedFile: second.txt:content

// Tests that a hard link is saved to the host disk.
//
// - The program writes first.txt and creates a hard link to it, second.txt.
// - It removes first.txt, which must then be gone.
// - After the program exits, `ExpectedFile` above reads second.txt on the host.

#include <assert.h>
#include <fcntl.h>
#include <unistd.h>

int main(void) {
  int fd = open("first.txt", O_CREAT | O_TRUNC | O_WRONLY, 0644);
  assert(fd >= 0);
  assert(write(fd, "content", 7) == 7);
  assert(close(fd) == 0);

  unlink("second.txt");  // remove the link from a previous run
  assert(link("first.txt", "second.txt") == 0);

  assert(unlink("first.txt") == 0);
  assert(access("first.txt", F_OK) != 0);
  return 0;
}
