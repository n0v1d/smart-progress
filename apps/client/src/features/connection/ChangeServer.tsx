import { useMutation } from "@tanstack/react-query";
import { ConfirmButton } from "../../components";
import { forgetServer } from "../../lib/native";

export function ChangeServer({ onDisconnected }: { onDisconnected: () => void }) {
  const disconnect = useMutation({ mutationFn: forgetServer, onSuccess: onDisconnected });
  return (
    <ConfirmButton
      variant="ghost"
      label="Change server"
      title="Disconnect from this server?"
      detail="You will be signed out on this computer. Nothing on the server is deleted."
      confirmLabel="Disconnect"
      busy={disconnect.isPending}
      error={disconnect.error}
      onConfirm={() => disconnect.mutate()}
    />
  );
}
