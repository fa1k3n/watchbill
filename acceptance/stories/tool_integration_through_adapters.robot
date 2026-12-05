*** Settings ***
Documentation     Story #497, tool integration through adapters: none by default.
Library           ../WbLibrary.py
Test Tags         story-497
Test Teardown     Close The Folder


*** Test Cases ***
Without the adapters' package, wb add --from refuses and names the package to install
    [Documentation]    Ongoing: #188 and #429 build the adapters and their package.
    [Tags]    ongoing
    In A Repository Set Up For Watchbill
    Run Wb    add    --from    github    12
    Exit Status Should Be    1
    The Refusal Of Should Say    add    watchbill-adapters

With gh not signed in, wb add --from github refuses and says how to sign in
    [Documentation]    Ongoing: #188 builds the adapters; #551 says the refusal.
    ...    The refusal's own line names the step, not only some line of the output (#546).
    ...    For a machine with the package `watchbill-adapters`, or a `github` adapter of the test's own once #188 lands;
    ...    the test above is for a machine without the package.
    [Tags]    ongoing
    In A Repository Set Up For Watchbill
    Gh Is Not Signed In
    Run Wb    add    --from    github    12
    Exit Status Should Be    1
    The Refusal Should Say    gh auth login
