# Julka

A desktop app that runs coding agents on the user's projects and brings their work back to the places where code is shared.

## Language

**Project**:
A local git checkout the user works in, optionally linked to the **Forge** that hosts it.
_Avoid_: Repository, workspace

**Forge**:
The service hosting a **Project**'s shared code and the discussion around it, such as GitHub or a GitLab instance.
_Avoid_: Provider, host, remote

**Ticket**:
A piece of work requested on a **Forge**, such as a GitHub or GitLab issue.
_Avoid_: Issue, task

**Pull request**:
A proposed change to a **Project**'s code, waiting on its **Forge** to be reviewed and merged.
_Avoid_: Merge request, MR, PR, change request
