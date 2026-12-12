@echo off
if exist dick-desktop.exe (
  start "" dick-desktop.exe
) else (
  cargo run -p dick-desktop --release
)

