//#MappedDirectory: $temp:/listing
//#CurrentDirectory: /listing
//#ExpectedStdout: large directory listed

// Reads a directory that needs many fd_readdir calls.
//
// - The program creates 3000 files and lists the directory. Each name must appear once.
// - It adds one more file, rewinds the stream and lists again. The new file must appear.

#include <assert.h>
#include <dirent.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

#define FILES 3000

static void create_file(const char* name) {
  int fd = open(name, O_CREAT | O_WRONLY | O_TRUNC, 0600);
  assert(fd >= 0);
  assert(close(fd) == 0);
}

// Reads the whole stream. Returns 1 when "late.txt" was listed.
static int list_all(DIR* dir) {
  static unsigned char seen[FILES];
  memset(seen, 0, sizeof(seen));
  int late = 0;
  int count = 0;
  struct dirent* entry;
  while ((entry = readdir(dir)) != NULL) {
    int number;
    if (strcmp(entry->d_name, ".") == 0 || strcmp(entry->d_name, "..") == 0) {
      continue;
    }
    if (strcmp(entry->d_name, "late.txt") == 0) {
      late++;
      continue;
    }
    assert(sscanf(entry->d_name, "file-%d.txt", &number) == 1);
    assert(number >= 0 && number < FILES);
    assert(seen[number] == 0);
    seen[number] = 1;
    count++;
  }
  assert(count == FILES);
  assert(late <= 1);
  return late;
}

int main(void) {
  char name[32];
  for (int i = 0; i < FILES; i++) {
    snprintf(name, sizeof(name), "file-%04d.txt", i);
    create_file(name);
  }

  DIR* dir = opendir(".");
  assert(dir != NULL);
  assert(list_all(dir) == 0);

  create_file("late.txt");
  rewinddir(dir);
  assert(list_all(dir) == 1);
  assert(closedir(dir) == 0);

  printf("large directory listed\n");
  return 0;
}
