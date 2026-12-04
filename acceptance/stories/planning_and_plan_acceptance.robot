*** Settings ***
Documentation     Story #492, planning and plan acceptance: a job becomes a signed plan in git.
Library           ../WbLibrary.py
Test Tags         story-492
Test Teardown     Close The Folder


*** Test Cases ***
A job added is listed as a job in no plan, and wb rm takes it out
    [Documentation]    Passing: wb add takes a job in, wb status lists it, wb rm takes it out.
    The Organisation Has A File Of Levels And One Runner
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign Is Named
    Run Wb    add    -m    The brake controller holds its torque when the pedal is released.    --name    brakes
    Exit Status Should Be    0
    Run Wb    status    --format    json
    Exit Status Should Be    0
    Standard Output Should Contain    "kind":"job"
    Standard Output Should Contain    "name":"brakes"
    Run Wb    rm    brakes
    Exit Status Should Be    0
    Run Wb    status    --format    json
    Standard Output Should Not Contain    "kind":"job"

wb add --dry-run says what it would take in and writes nothing
    [Documentation]    Passing: wb add -n says the job it would take in, and wb status lists no job.
    The Organisation Has A File Of Levels And One Runner
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign Is Named
    Run Wb    add    -n    -m    A job that is only looked at.    --name    looked-at
    Exit Status Should Be    0
    Standard Output Should Contain    looked-at
    Run Wb    status    --format    json
    Standard Output Should Not Contain    "kind":"job"
