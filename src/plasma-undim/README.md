# plasma-undim

Works around [KDE bug 513809](https://bugs.kde.org/show_bug.cgi?id=513809), which leaves Plasma's
screens dimmed to 30%, 6.8.4 included. When the displays wake, the session unlocks or input returns
after a minute idle, it sets each output below 100% back to 100%, and `plasma-undim --once` does it
right away. [installing.md](installing.md) says what it puts where and how to remove it.
[kde-undim-on-unlock](https://github.com/v1ld/kde-undim-on-unlock) came first and checks one output.
