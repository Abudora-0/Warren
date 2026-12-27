# Warren 1.2.0

This release fixes GitHub sign-in and makes Warren easier to find your way around.

## Fixed

**GitHub works.** In 1.1.0 every request to GitHub crashed with "provider is Rustls but feature is not enabled", so sign-in, publishing, check results and re-running failed jobs did not work. They do now.

## Easier to use

**Navigation on the left.** Repos, New repo, Guide and Settings are always in the same place. Every screen inside a repo has a Back button above its title, and Esc, Alt+Left and the back button on your mouse do the same.

**Overview.** Your repos are now cards that say what each one needs, such as "2 files not committed yet" or "Saved, but only on this PC", sorted into those waiting for you, those up to date and those only on this PC. Map and List are still there, and Warren remembers which one you picked.

**Guide.** A new screen takes you from a folder to a project on GitHub in five steps, ticks off each one as you do it and explains the words you will meet. Press F1 to open it.

## Things to know

- **The installer is not code signed yet.** Windows SmartScreen may warn you. Choose More info, then Run anyway.
- Git 2.30 or newer must already be installed.

## Download

`Warren_1.2.0_x64-setup.exe`, about 4.7 MB, Windows only.
