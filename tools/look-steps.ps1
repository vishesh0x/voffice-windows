# The steps of tools/look.ps1. Each part starts the program again.
Start-Voffice
Shot 'home'
Tree
Faults
Stop-Voffice
foreach ($t in 'docx', 'xlsx', 'pptx', 'pdf') {
    Start-Voffice @("$fixtures\complex.$t")
    Shot $t
    Faults
    Stop-Voffice
}
