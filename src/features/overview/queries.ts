import { useQuery } from "@tanstack/react-query";
import { ipc } from "@/lib/ipc";
import { queryKeys } from "@/lib/query";

export function useUvStatus() {
  return useQuery({ queryKey: queryKeys.uvStatus, queryFn: ipc.getUvStatus });
}
