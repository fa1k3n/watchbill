*** Settings ***
Documentation     Story #497, tool integration through adapters: none by default.
Library           ../WbLibrary.py
Test Tags         story-497
Test Teardown     Close The Folder


*** Test Cases ***
Without the adapters' package, wb plan -b --from refuses and names the package to install
    [Documentation]    Ongoing: #188 and #429 build the adapters and their package.
    [Tags]    ongoing
    In A Repository Set Up For Watchbill
    Run Wb    plan    -b    brakes    --from    github    12
    Exit Status Should Be    1
    The Refusal Of Should Say    plan    watchbill-adapters

With gh not signed in, wb plan -b --from github refuses and says how to sign in
    [Documentation]    Ongoing: #188 builds the adapters; #551 says the refusal.
    ...    The refusal's own line names the step, not only some line of the output (#546).
    ...    For a machine with the package `watchbill-adapters`, or a `github` adapter of the test's own once #188 lands;
    ...    the test above is for a machine without the package.
    [Tags]    ongoing
    In A Repository Set Up For Watchbill
    Gh Is Not Signed In
    Run Wb    plan    -b    brakes    --from    github    12
    Exit Status Should Be    1
    The Refusal Should Say    gh auth login

With the package, a job is taken in from a GitHub issue, and its record names the adapter
    [Documentation]    Ongoing: #188 reads the adapters of the package watchbill-adapters (#429), which the stories workflow installs beside wb (WB-ADAPT-31).
    [Tags]    ongoing    WB-STORY-121    WB-ADAPT-25
    In A Repository Set Up For Watchbill
    The Repository Uses The Adapter    github    repository=owner/name
    The Tool Answers Every Issue With    gh    The brakes squeal when cold.
    Run Wb    plan    -b    brakes    --from    github    12
    Exit Status Should Be    0
    The Job Of The Text Should Be Its Blob    The brakes squeal when cold.
    The Record Of The Job Of The Text Should Name The Adapter    The brakes squeal when cold.    github

With the package, a job is taken in from a GitLab issue, and its record names the adapter
    [Documentation]    Ongoing: #188 reads the adapters of the package watchbill-adapters (#429), which the stories workflow installs beside wb (WB-ADAPT-31).
    [Tags]    ongoing    WB-STORY-121    WB-ADAPT-25
    In A Repository Set Up For Watchbill
    The Repository Uses The Adapter    gitlab    repository=owner/name
    The Tool Answers Every Issue With    glab    The brakes squeal when warm.
    Run Wb    plan    -b    brakes    --from    gitlab    12
    Exit Status Should Be    0
    The Job Of The Text Should Be Its Blob    The brakes squeal when warm.
    The Record Of The Job Of The Text Should Name The Adapter    The brakes squeal when warm.    gitlab

A team's adapter that misses an operation of its kind is refused, naming the operation
    [Documentation]    Ongoing: #188 holds an adapter to its form when it is loaded.
    [Tags]    ongoing    WB-STORY-122    WB-CONF-70
    In A Repository Set Up For Watchbill
    The Team Has A Tracker Adapter    tracker    myteam/tracker    tracker-tool    issue_text
    The Repository Uses The Adapter    myteam/tracker
    Run Wb    plan    -b    brakes    --from    myteam/tracker    12
    Exit Status Should Be    1
    The Refusal Should Say    issue_address

wb doctor --adapters lists the team's adapter that loads, and says the one that does not
    [Documentation]    Ongoing: #188 builds wb doctor --adapters.
    [Tags]    ongoing    WB-STORY-123    WB-CONF-81
    In A Repository Set Up For Watchbill
    The Team Has A Tracker Adapter    tracker    myteam/tracker    tracker-tool
    The Team Has A Tracker Adapter    broken    myteam/broken    tracker-tool    issue_text
    Run Wb    doctor    --adapters
    Exit Status Should Be    0
    Standard Output Should Contain    myteam/tracker
    Standard Output Should Not Contain    myteam/broken
    Standard Error Should Contain    broken.yml

With the tool of the adapter not installed, wb plan -b --from refuses and names the tool to install
    [Documentation]    Ongoing: #188 gives not_installed and says the step (#551).
    [Tags]    ongoing    WB-STORY-124    WB-ADAPT-2
    In A Repository Set Up For Watchbill
    The Team Has A Tracker Adapter    tracker    myteam/tracker    wb-acceptance-no-such-tool
    The Repository Uses The Adapter    myteam/tracker
    Run Wb    plan    -b    brakes    --from    myteam/tracker    12
    Exit Status Should Be    1
    The Refusal Should Say    wb-acceptance-no-such-tool
    The Refusal Should Say    install
