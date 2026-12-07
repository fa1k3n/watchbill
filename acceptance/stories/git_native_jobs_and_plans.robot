*** Settings ***
Documentation     Story #518, git-native jobs and plans: jobs are blobs with signed provenance, a plan is named by its
...               first commit, names are aliases. Every check here is made with git alone, never with wb's words.
Library           ../WbLibrary.py
Test Tags         story-518    ongoing
Test Setup        A Repository Where A Person May Add Jobs
Test Teardown     Close The Folder


*** Variables ***
${TEXT}           The brake controller holds its torque when the pedal is released.


*** Test Cases ***
A job's hash is git hash-object of its text
    [Documentation]    Passing: a job is already named by git's own hash of its text, and its ref holds the blob.
    [Tags]    -ongoing
    Run Wb    add    -m    ${TEXT}
    Exit Status Should Be    0
    The Job Of The Text Should Be Its Blob    ${TEXT}

The same text taken in from two sources keeps both intakes
    [Documentation]    #520: one job for one text; each intake is a signed commit on the plan's ref with its own source.
    [Tags]    -ongoing
    Run Wb    plan    -b    brakes    -m    ${TEXT}    --source    requirements/brake.md:42
    Exit Status Should Be    0
    Run Wb    plan    -b    brakes    -m    ${TEXT}    --source    https://tracker.example.org/12
    Exit Status Should Be    0
    The Only Plan Should Hold The Job Of The Text Once With Signed Intakes From
    ...    ${TEXT}    requirements/brake.md:42    https://tracker.example.org/12

A plan's tree holds its jobs as blobs, and no plan.yml
    [Documentation]    #521: the plan's tree is its membership.
    Run Wb    add    -m    ${TEXT}    --name    brakes
    Run Wb    plan    brakes    -b    brakes
    Exit Status Should Be    0
    The Only Plan Should Hold The Job Of The Text And No Plan Yml    ${TEXT}

A plan is named by its first commit, and its name is an alias
    [Documentation]    #521: the plan's ref is named by its root commit, which has no parent; -b writes an alias.
    Run Wb    add    -m    ${TEXT}    --name    brakes
    Run Wb    plan    brakes    -b    brakes
    Exit Status Should Be    0
    The Only Plan Should Be Named By Its First Commit And Have The Alias    brakes

Each job's signed intake is a parent of the commit that added it to the plan
    [Documentation]    #518's invariant: every blob under jobs/ is held by a parent, other than the first, of the commit that added it.
    Run Wb    add    -m    ${TEXT}    --name    brakes
    Run Wb    plan    brakes    -b    brakes
    Exit Status Should Be    0
    Each Job Of The Only Plan Should Have Its Intake As A Parent


*** Keywords ***
A Repository Where A Person May Add Jobs
    The Organisation Has A File Of Levels And One Runner
    In A Repository Set Up For Watchbill
    The Repository Is Of The Level    public
    A Person Who May Sign Is Named
