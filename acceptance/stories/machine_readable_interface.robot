*** Settings ***
Documentation     Story #502, the machine-readable interface for the editor: versioned JSON forms.
Library           ../WbLibrary.py
Test Tags         story-502
Test Teardown     Close The Folder


*** Test Cases ***
Every line of wb log as JSON carries format 1
    [Documentation]    Ongoing: wb log --format json is built by #380.
    [Tags]    ongoing
    In A Repository Set Up For Watchbill
    Run Wb    log    --format    json
    Exit Status Should Be    0
    Every Line Of Standard Output Should Carry Format 1

Every line of wb status as JSON carries format 1, the repository first
    [Documentation]    Passing: wb status --format json (#378), as the extension reads it.
    In A Repository Set Up For Watchbill
    Run Wb    status    --format    json
    Exit Status Should Be    0
    Every Line Of Standard Output Should Carry Format 1
    Standard Output Should Contain    "kind":"repository"

Every line of wb doctor as JSON carries format 1
    [Documentation]    Ongoing: #379 builds wb doctor --format json.
    [Tags]    ongoing
    In A Repository Set Up For Watchbill
    Run Wb    doctor    --format    json
    Every Line Of Standard Output Should Carry Format 1

A plan to accept says in wb status as JSON since when it has waited
    [Documentation]    Ongoing: #530 adds waits_for.since, here the time of the commit that wrote the plan's file.
    [Tags]    ongoing
    In A Repository Set Up For Watchbill
    A Person Who May Sign Is Named
    The Tracker Is A Folder Of The Repository
    The Planner Has Written The File Of The Plan At    184    2026-11-24T09:12:40Z
    Run Wb    status    --format    json
    Exit Status Should Be    0
    Every Line Of Standard Output Should Carry Format 1
    The Plan Should Wait For    184    person    accept
    The Plan Should Have Waited Since    184    2026-11-24T09:12:40Z
