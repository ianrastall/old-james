using Jupiter.UI;
using Microsoft.UI.Xaml.Controls;

namespace OldJames.Cards;

public sealed partial class SettingsDialog : ContentDialog
{
    internal SettingsDialog(AccentService accent)
    {
        InitializeComponent();
        AccentSetting.Service = accent;
    }
}
