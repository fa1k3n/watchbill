*** Settings ***
Documentation     Story #518, git-native jobs and plans: jobs are blobs with signed provenance, a plan is named by its
...               first commit, which names it once. Every check here is made with git alone, never with wb's words.
Library           ../WbLibrary.py
Test Tags         story-518    ongoing
Test Setup        A Repository Where A Person May Add Jobs
Test Teardown     Close The Folder


*** Variables ***
${TEXT}           The brake controller holds its torque when the pedal is released.
${OTHER}          The doors stay shut while the train moves.


*** Test Cases ***
A job's hash is git hash-object of its text
    [Documentation]    Passing: a job is named by git's own hash of its text, and its plan's tree holds the blob (#655).
    [Tags]    -ongoing    WB-JOB-253    WB-JOB-267
    Run Wb    plan    -b    brakes    -m    ${TEXT}
    Exit Status Should Be    0
    The Job Of The Text Should Be Its Blob    ${TEXT}

The same text taken in from two sources keeps both intakes
    [Documentation]    #520: one job for one text; each intake is a signed commit on the plan's ref with its own source.
    [Tags]    -ongoing    WB-JOB-253    WB-JOB-254
    Run Wb    plan    -b    brakes    -m    ${TEXT}    --source    requirements/brake.md:42
    Exit Status Should Be    0
    Run Wb    plan    -b    brakes    -m    ${TEXT}    --source    https://tracker.example.org/12
    Exit Status Should Be    0
    The Only Plan Should Hold The Job Of The Text Once With Signed Intakes From
    ...    ${TEXT}    requirements/brake.md:42    https://tracker.example.org/12

A plan's tree holds its jobs as blobs, and no plan.yml
    [Documentation]    #521: the plan's tree is its membership.
    [Tags]    -ongoing    WB-JOB-267
    Run Wb    plan    -b    brakes    -m    ${TEXT}
    Exit Status Should Be    0
    The Only Plan Should Hold The Job Of The Text And No Plan Yml    ${TEXT}

A plan is named by its first commit, which names it once
    [Documentation]    #521 (the owner, 2026-12-08): the plan's ref is named by its first commit, which has no parent and
    ...    is its first intake; -b writes the name once, in that commit, and a later -b of it takes the text into the same
    ...    plan. There is no alias ref.
    [Tags]    -ongoing    WB-JOB-265    WB-JOB-266    WB-JOB-268    WB-JOB-269    WB-JOB-274
    Run Wb    plan    -b    brakes    -m    ${TEXT}
    Exit Status Should Be    0
    Run Wb    plan    -b    brakes    -m    ${OTHER}
    Exit Status Should Be    0
    The Only Plan Should Be Named By Its First Commit Which Names    brakes

Each job of a plan came in through a signed intake on the plan's line
    [Documentation]    #518's invariant, as #521 keeps #520's intakes: every blob under jobs/ came in through a signed
    ...    commit on the plan's first-parent line that names it, with its trailers, and no commit has a second parent.
    [Tags]    -ongoing    WB-JOB-253    WB-JOB-275
    Run Wb    plan    -b    brakes    -m    ${TEXT}
    Exit Status Should Be    0
    Run Wb    plan    -b    brakes    -m    ${OTHER}    --source    requirements/doors.md:7
    Exit Status Should Be    0
    Each Job Of The Only Plan Should Have Come In Through A Signed Intake On Its Line


*** Keywords ***
A Repository Where A Person May Add Jobs
    The Organisation Has A File Of Levels And One Runner
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign Is Named
