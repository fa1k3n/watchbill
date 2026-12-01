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
    Standard Error Should Contain    watchbill-adapters
