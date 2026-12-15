export interface Ticket {
  id: number;
  title: string;
  description: string | null;
  status: string;
  priority: string;
  assignee_id: number | null;
  customer_id: number;
  created_at: string;
  updated_at: string;
}
