*** Settings ***
Documentation     Story #495, session isolation and confidentiality: no session where the organisation has said nothing.
Library           ../WbLibrary.py
Test Tags         story-495
Test Teardown     Close The Folder


*** Test Cases ***
With no organisation's file, no prompt is handed out and the file is named
    [Documentation]    Passing: with no organisation's file, no AI is allowed (docs/revision.md).
    In A Repository Set Up For Watchbill
    Run Wb    prompt    coder
    Exit Status Should Not Be    0
    Standard Output Should Be Empty
    The Refusal Of Should Say    prompt    organisation
