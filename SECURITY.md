# Security policy

## Supported versions

ShotHop is pre-alpha. Security fixes go into the latest release only.

## Reporting a vulnerability

Please **don't open a public issue** for security problems.

Report them privately through GitHub's [private vulnerability reporting](https://github.com/mrakiyaaa/shothop/security/advisories/new) ("Report a vulnerability" on the Security tab). Include:

- what the problem is and what an attacker could do with it,
- steps to reproduce, and
- the ShotHop, Windows and Android versions you used.

You should get a reply within 7 days. Once a fix is released, the advisory is published with credit to you, unless you'd rather stay anonymous.

## Scope

ShotHop runs adb against phones you connect and listens only on your local network for Wi-Fi debugging. Things we especially want to hear about:

- ways to reach a phone or the PC through ShotHop that the user didn't allow,
- screenshots or personal data leaving the PC, or showing up in logs,
- problems in the installer or the update mechanism.
